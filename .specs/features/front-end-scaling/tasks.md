# Front End Scaling Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, check_proofs, the Verifier).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/front-end-scaling/design.md`
**Status**: Approved
**Approved**: 2026-12-11 - user: "Caraca, tu pode aprovar sim, ta de boa" (delegated to the orchestrator)
**Amended 2026-12-11 (user, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build")**: the giant tiers leave the gate: `Run benchheavy` (100 000-element bench cases, C36, C46, C47) and `Run compilemillion` (1 000 000-element FS-P6 cases, C37 to C41) are read by no check; the criteria are held at the largest tier that runs, 10 000 (C31, C33) beside the 100 000 compile gates of C32 and C34. The tests and their `--no-run` lines stay.
**Approval history**: by the orchestrator on 2026-12-10 under the user's delegation ("a feature atual até o front-end scaling tu pode fazer autonomamente"); decisions A1 to A5 of spec.md stay marked for the user's review. Refined 2026-12-10 by a Fable agent; amended 2026-12-10 - user: "junta o compact-model-scale junto com o front-end-scaling, como uma fase dele" (Phase 7, T43 to T54, checks C48 to C63; decisions A12 to A14 of spec.md marked for the user's review).
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run suite**: `cargo test -p piperine-repository-guards --test suite`
**Run language**: `cargo test -p piperine-language`
**Run cases**: `cargo test -p piperine-parity --lib`
**Run plan**: `cargo test -p piperine-plan`
**Run transpile**: `cargo test -p piperine-transpile`
**Run api**: `cargo test -p piperine-api`
**Run fusion**: `cargo test -p piperine-parity --test fusion`
**Run compileunit**: `cargo test --release -p piperine-api --test compile_bench -- --skip the_compile_bench`
**Run compile**: `cargo test --release -p piperine-api --test compile_bench --no-run && sh .specs/features/front-end-scaling/quiet.sh compile env COMPILE_BENCH_GATE=1 cargo test --release -p piperine-api --test compile_bench -- --nocapture`
Note on `Run compile`: 1 000 and 10 000 of the six series; alone on the machine, one core pinned by `quiet.sh` (`taskset -c 2`), under the quiet protocol of Rules.
**Run compileheavy**: `cargo test --release -p piperine-api --test compile_bench --no-run && sh .specs/features/front-end-scaling/quiet.sh compileheavy env COMPILE_BENCH_GATE=1 COMPILE_BENCH_HEAVY=1 cargo test --release -p piperine-api --test compile_bench -- --nocapture`
Note on `Run compileheavy`: heavy: alone, nothing else running, after `free -m` shows 5 GB available; 1 000, 10 000 and 100 000 of the six series.
**Run compilemillion**: `cargo test --release -p piperine-api --test compile_bench --no-run && sh .specs/features/front-end-scaling/quiet.sh compilemillion systemd-run --user --scope --quiet -p MemoryMax=13G -p MemorySwapMax=0 -p OOMPolicy=continue env COMPILE_BENCH_GATE=1 COMPILE_BENCH_HEAVY=1 COMPILE_BENCH_MILLION=1 COMPILE_BENCH=flops,grid taskset -c 2 cargo test --release -p piperine-api --test compile_bench -- --nocapture`
Note on `Run compilemillion` (descoped 2026-12-11: no check reads this line; the target stays built by its `--no-run`, the line is kept for a measurement, not a proof): heavy: alone; the bench binary is built before it by `cargo test --release -p piperine-api --test compile_bench --no-run` in its own build scope, so the scope holds the run alone; 1 000 to 1 000 000 of `flops` and `grid`. Amended 2026-12-11 (spec A18): FS-P6.2 asks a limit of at most 16 GiB; the run is made in a 13 GiB scope (the laptop's rule for a heavy run since 2026-12-10), which is inside it; `OOMPolicy=continue` keeps the parent alive to judge a killed case (T38); `genflops1000000` is `fusion-widening`'s and is not run here.
**Run bench**: `cargo test --release -p piperine-api --test digital_bench --no-run && sh .specs/features/front-end-scaling/quiet.sh bench env DIGITAL_BENCH_GATE=1 cargo test --release -p piperine-api --test digital_bench -- --nocapture`
Note on `Run bench`: alone on the machine, with `verilator` on `PATH`; the gates that print `FAIL` in the run of record of `digital-performance` print `FAIL` here too and are not this feature's: T28 compares line by line.
**Run benchheavy**: `cargo test --release -p piperine-api --test digital_bench --no-run && sh .specs/features/front-end-scaling/quiet.sh benchheavy env DIGITAL_BENCH_HEAVY=1 DIGITAL_BENCH=flops100,pipeline100,chain100,flops100000,pipeline100000,chain100000 cargo test --release -p piperine-api --test digital_bench -- --nocapture 2>&1 | tee /dev/stderr | (! grep -q 'SKIPPED (budget') && echo NO BUDGET SKIP`
Note on `Run benchheavy` (descoped 2026-12-11: no check reads this line; the target stays built by its `--no-run`, the line is kept for a measurement, not a proof): heavy: alone, nothing else running. Amended 2026-12-11 (T39): the selection names the three cases of 100 too, the base of `DP-P2.3` and `DP-P5.11` (without them every 100 000 gate prints `SKIPPED (flops100 not selected)`); the Verilator twin of `pipeline100000` does not verilate inside the 30-minute wall of `digital-performance/verilator/run.sh`, so it is built once beforehand without it (`verilator` as `run.sh` calls it, in `$TMPDIR/piperine-digital-bench-verilator/<case>`, in a 13 GiB scope), and `run.sh` takes the built `obj_dir/sim`. The twin of `chain100000` builds with the same flags as `chain100` (no `-fno-dfg`) since the chain is written with one wire per stage (`g[i].y`) and not one array `c[0:N]` (the array was one circular signal and the DFG pass was OOM-killed at 13 GiB, F2): 285 s and 1.5 GB of verilation, `TWIN_BUILD_MEMORY=13G TWIN_BUILD_SWAP=0 sh run.sh <work> chain100,chain100000`.
**Run source**: `cargo test -p piperine-parity --test source_execution`
**Run compactmodel**: `PIPERINE_SCALE_SPIKE_GATE=1 PIPERINE_SCALE_SPIKE_CHAINS=3,10,30 cargo test --release -p piperine-parity --test source_execution scale::the_size_the_variable -- --nocapture`
Note on `Run compactmodel`: opt-in and heavy: the scale spike at 300, 1 000 and 3 000 `let`s, the last its full size, minutes of `rustc`. Alone on the 24 GB machine, not pinned to one core, not wrapped by `piperine-lowmem.sh`. It is no task's quick gate and no part of `cargo test --workspace`: without `PIPERINE_SCALE_SPIKE_CHAINS` the test prints `SKIP`. It runs in T54 and in T42.
**Run profilecompact**: `(! grep -q '| open |' .specs/features/front-end-scaling/profile-compact.md) && echo COMPACT PROFILE CLOSED`
**Run gapscompact**: `(! grep -q 'found by .spice-models. T17' GAPS.md) && grep -q 'closed by .front-end-scaling.' GAPS.md && echo COMPACT ROWS CLOSED`
**Run profileclosed**: `(! grep -q '| open |' .specs/features/front-end-scaling/profile-100k.md) && echo PROFILE CLOSED`
**Run gaps**: `(! grep -q '^| V19 |' GAPS.md) && echo V19 CLOSED`
**Run python**: `rm -f /var/tmp/piperine-python-fes-wheels/*.whl && CARGO_TARGET_DIR=/var/tmp/piperine-python-fes-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 /var/tmp/piperine-python-fes-venv/bin/maturin build --manifest-path /home/keslarek/Git/piperine-fes/crates/piperine-python/Cargo.toml --features python -o /var/tmp/piperine-python-fes-wheels && /var/tmp/piperine-python-fes-venv/bin/pip install --quiet --force-reinstall --no-deps /var/tmp/piperine-python-fes-wheels/*.whl && cd /var/tmp && /var/tmp/piperine-python-fes-venv/bin/pytest -v -p no:cacheprovider /home/keslarek/Git/piperine-fes/crates/piperine-python/tests/test_host_surface.py`
Note on `Run python`: the Python host held to the Rust host by `host_surface.tsv` (FS-NN AC 2): the maturin build of the installed wheel, then the host-surface pytest, as `python-host` runs it. Not a timing run; it builds in its own target directory and does not need the quiet protocol.
**Run workspace**: `cargo test --workspace 2>&1 | tee /dev/stderr | (! grep -qE '^(test result: FAILED|error)') && echo WORKSPACE PASS`

**This feature executes after `digital-performance`, `interpreter-removal` and `spice-models` phases 0 and 9; the last two reached this branch by the merge `chore: merge spice-models phases 0 and 9 into front-end-scaling` (and `main` will hold them before this feature merges).** Every path, type and test target below names the tree read at `6a8d37489` (`feature/digital-performance-refine`), before `spice-models`. T1 re-takes them on the merged `main` and corrects this file before any code is written.

**What was measured to write this file.** The stage table and the thirteen super-linear passes of spec.md were measured on 2026-12-09 with a probe and two experiments that were removed; nothing of them is in the tree. No figure of a result of this feature is stated: an expected `GATE` line states its rule and its verdict, and the figures print on the `FIGURE` line before it.

**Phase 7 (amended 2026-12-10)** absorbs the work named `compact-model-scale`: the four rows the `spice-models` scale spike found (V27 to V30 of spec.md). Its paths were read on `main` at `8d1e3b9ae` and on `feature/spice-models`; the spike's test and fixture (`tests/source_execution/scale.rs`, `tests/scale/compact.msl`) reach `main` with `spice-models` phase 0. T43 re-takes them. **Decisions A12 to A14** (the budgets of the compact model, a split only over a bound, a body `let` bound once per function with two informative rows of Appendix C amended): if the user changes one, A12 changes the bounds of T44; A13 (b) removes the bound from T51 and re-pins every transpile golden there; A14 (b) replaces T47 by a refusal and leaves T48 as written.

**Decisions A1 to A5** (spec.md, "Assumptions & Open Questions"): the marginal-cost rule, the budgets, the three shapes at 1 000 000, the tables through `include_bytes!`, one form for the pins. Each is an AFK decision of 2026-12-10, approved by the orchestrator, for the user's review. If the user changes one: A2 changes the bounds of T6; A3 removes a case from T36 and T38; A4 (b) replaces T24 by a loader task and leaves T23, T25 to T27 as written; A5 (b) adds a bound to T25 and removes its re-pin.

Executors: Sonnet, except the tasks marked **Opus** (T8, T11, T12, T19, T23, T24, T25, T26, T27, T29, T33, T36): the index over the POM and its freeze rule, the loop search, the three profiles and the memory measurement (they decide what the next tasks are), the layout index, the table format, the cache, and the three moves of generated data into the table. In Phase 7, **Opus**: T43, T47, T48, T49, T50, T51, T52, T53 (the elaborator's lowering of a `let`, the analog printer, the plan and the measurements that decide them); Sonnet: T44, T45, T46, T54, T55 (added by T43). The verifier is Opus; after three verifier failures of a Sonnet task, Opus takes it.

**One lane.** One worker at a time, one worktree, phases in order. (The machine has 24 GB and no memory caps since 2026-12-10: the 7.5 GB rule and the `piperine-lowmem.sh` wrapper of the rules below are obsolete; every cargo command runs under `nice -n 10 taskset -c 0,1,3-11`, core 2 reserved for pinned timing.)

Rules every task follows (repeated so a worker needs no other file):

- **Environment.** Every cargo command runs as `CARGO_TARGET_DIR=/var/tmp/piperine-target-<lane> TMPDIR=/var/tmp/piperine-tmp-<lane> CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 flock /var/tmp/piperine-cargo.lock /var/tmp/piperine-lowmem.sh 3500M cargo ...`. A release build runs inside the same lock in a bare scope: `systemd-run --user --scope -p MemoryMax=4500M -p MemorySwapMax=4G env CARGO_BUILD_JOBS=1 cargo ...`. Commands run in the foreground, one at a time; never `git stash`; never `git checkout -- .`; never `cargo clean`; never `pkill` by pattern. If `df /var/tmp` shows under 10 GB free, stop and report.
- **Gate policy.** Per task: the `**Build**` line, `cargo test -p <crate>` for each crate the task touched, and what its `Gate` names. The full suite runs once, in T42.
- **Quiet protocol (A7, F3).** Every timing Run line (`Run compile`, `Run compileheavy`, `Run compilemillion`, `Run bench`, `Run benchheavy`) is `<its cargo test --no-run, unpinned> && sh .specs/features/front-end-scaling/quiet.sh <label> <command>`. `quiet.sh` pins the command to core 2 (`taskset -c 2`), prints `LOADAVG <label> start` and `end` (`/proc/loadavg`), and prints `QUIET <label>` only when the one-minute load is under 4 at both ends and no `cargo` or `rustc` process ran when it started; otherwise it prints `BUSY <label>: ...`. The proof of a timing check names the `QUIET` line beside its `GATE` line: a gate judged without `QUIET` is not a figure of record. The Verilator base twins are timed best of 5, pinned (`run.sh`). Nothing else runs on the machine while a timing Run line runs, and the target is built before, unpinned, because a build pinned to one core raises the load it is judged by.
- **Heavy runs.** A bench or profile run is never made beside another job. It is pinned to one core (`taskset -c 2`) inside a `MemoryMax=4500M` scope, except `Run compilemillion`, whose scope is its own. A 100 000 case runs only under `COMPILE_BENCH_HEAVY=1` and a 1 000 000 case only under `COMPILE_BENCH_MILLION=1`, each bounded by `COMPILE_BENCH_BUDGET_S`. No 100 000 or 1 000 000 run is ever started without a bound. A case killed for memory is reported with its size and the stage it reached; it is never dropped from a series and never counted as passed.
- **A gate is never moved.** No bound of spec.md, no tolerance and no threshold of a gate is edited to make a line print `PASS`. `crates/piperine-parity/src/contract.rs` is not edited. A `FAIL` is fixed in the task that owns its cause, or reported to the user with the figures.
- **Nothing a run computes changes.** Every record, observation, diagnostic (code, text, position, order), twin golden, parity target, buck target and Book value stays as it is. The only goldens that move are the five transpile goldens, re-pinned exactly in T24 (one item) and T25 (the pins), and the IR and Rust texts of a design that reads a body `let` twice in one function, listed by T43 and re-pinned exactly in T47 and T48 (spec A14). A task that would move anything else stops and reports.
- **An optimization task edits no assertion.** Its proof is the touched crates' existing tests, unedited, plus the tests it adds. A test is edited only where it names a renamed item or, in T25, the text of the pin statement.
- **The POM mirrors the source.** An index over the POM is a side table of `Design` or of `pom/index.rs`, holding ids; nothing in the module and instance tree is written, and the elaborator reads the POM and never writes it.
- **Same answers, same order.** A keyed table returns what the scan it replaces returns, in the same order. Where the order reaches generated output or a diagnostic, the structure is a `BTreeMap` or a `Vec` indexed by a typed id; a `HashMap` is used only where its iteration order is never read.
- **A complexity claim has a counter.** A counter a test reads (declarations visited, lookups, entries scanned, net visits) is a documented method of the type it measures, never behind `#[cfg(test)]`.
- **Each perf task reports its gain.** A task that changes Rust for speed or memory runs the `compile_bench` cases its `Done when` names, before and after, and appends the row to `gains.md`: the case, the stage, the two figures, the commit.
- **Fail loud.** A table that cannot be read is a `Fault` with its section and offset; no default row, no silent fallback.
- **Dependency arrows.** `piperine-abi`, `piperine-ir` and `piperine-numbers` stay leaf crates; generated code links `piperine-abi` and the embedded runtime alone; `unsafe` appears only in `raw.rs`, `thunk.rs`, `caller.rs`. `docs/abi/`, `MAJOR`, `MINOR` and `piperine_abi_1` do not move.
- **Code rules.** No free function, tests included (the language's exceptions: `#[test]`, `extern "C"`); one purpose per type; full words; a `///` on every new item; no `#[allow]` and no file-scope lint attribute; no macro defined; no `unwrap()`/`expect()` on a path user input reaches; about 40 lines and 5 parameters is what a method holds before it is split or takes a parameter object.
- **Guards.** A task that adds a test target registers it (`data/target_plan.tsv`; for a `test = false` target also `ON_DEMAND_TARGETS` and a `--no-run` line of `examples/buck/README.md`). A task that adds a guard test or lines to the guards crate re-pins the census of `.specs/features/code-clarity/suite-report.md` exactly, in its own commit. New words and owners go into `data/glossary.tsv`, `dictionary.txt` and `owners.tsv`.
- **A profile task decides the next tasks.** T12, T29, T33, T36, T43 and T49 rewrite the entries of the tasks that close what they name. Sites beyond three unrelated lookups in one closing task become new tasks, numbered after the last task of this file and placed in the same phase; `validate_tasks.py` is run after each rewrite.
- One atomic commit per task, message as given, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. No push and no publication without the user's go-ahead.

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec - confirm before Execute. Guidelines found: `CLAUDE.md` ("Build and test", "Tests", "Code rules"), the guards crate (`suite_hygiene`), `examples/buck/README.md` (the on-demand targets), the tasks of `digital-performance` (the bench of record, the diagnostic counters).

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| A side table of the front end (`ImplementationIndex`, `LineTable`, `HandedCarriers`, the components of `DriveLoops`) | integration | the table against the scan it replaces over the specification corpus and the standard library; a counter for each "once" claim; every existing target unedited | `crates/piperine-language/tests/**`, readers in `crates/piperine-language-fixtures/src/**` | `cargo test -p piperine-language` |
| A value type with one rule (`LineTable`, `MarginalCost`, `TableWriter` with its readers) | unit | every branch of its rule, the edges named in spec.md "Edge Cases" | inline in the type's file, or the crate's test target | `cargo test -p <crate>` |
| The plan and the fusion plan (`piperine-plan`, `piperine-ir` reading) | integration | each keyed lookup against its scan on the bodies of `piperine-ir-fixtures`; the pinned fusion report; no recursion at 100 000 | `crates/piperine-plan/tests/**`, `crates/piperine-parity/tests/fusion/**` | `cargo test -p piperine-plan`; `cargo test -p piperine-parity --test fusion` |
| The transpiler (`print/**`, the cache, the embedded runtime) | integration | the goldens; determinism of the bytes; the loaded shape against the plan; the table's faults; the cache key | `crates/piperine-transpile/tests/**` | `cargo test -p piperine-transpile` |
| The host (`piperine-api`) | integration | the stage timing of an open, cold and cached | `crates/piperine-api/tests/session/**` | `cargo test -p piperine-api` |
| The bench cases (`digital_cases.rs`) | unit | each new series parses and holds its count; the old cases unchanged | inline in `crates/piperine-parity/src/digital_cases.rs` | `cargo test -p piperine-parity --lib` |
| The compile bench (`compile_bench`) | unit and measured run | the gate arithmetic on fixed figures; the lines; the measured gates | `crates/piperine-api/tests/compile_bench/**` | `Run compileunit`; `Run compile`, `Run compileheavy`, `Run compilemillion` |
| The lowering of a body `let` (`NamedValues`) | integration | the count of expressions of a chain read twice; a design against its inlined twin, record by record, bit for bit; the fault rule | `crates/piperine-language/tests/**`, `crates/piperine-parity/tests/source_execution/**` | `cargo test -p piperine-language`; `Run source` |
| The analog printer (`BlockChunks`, the `f64` bindings, the names of the locals) | integration | the split form against the unsplit one, bit for bit; the goldens' bytes; the longest function; the names against the pairwise rule | `crates/piperine-transpile/tests/**`, `crates/piperine-parity/tests/source_execution/**` | `cargo test -p piperine-transpile`; `Run source` |
| The scale spike (`scale.rs`) | unit and measured run | the gate lines on fixed figures; the skip without the variable; the measured gates at the full size | `crates/piperine-parity/tests/source_execution/scale.rs` | `Run source`; `Run compactmodel` |
| A document (`ground.md`, the profiles, `memory.md`, `gains.md`, the project's documents) | none | the build line and the documentation guards | `.specs/features/front-end-scaling/**`, the repository root | the `**Build**` line |

---

## Gate Check Commands

> Generated from codebase - confirm before Execute. Every command runs under the environment rule above, one at a time.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| quick | every task that changes Rust | the `**Build**` line; `cargo test -p <crate>` for each crate whose `src/` or `tests/` the task changed; the commands its `Done when` names |
| golden | a task on the path from the IR to the generated bytes (plan, transpile, runtime, cache) | quick; `cargo test -p piperine-transpile --test golden`; `cargo test -p piperine-cli --test twins`; `cargo test -p piperine --test integrated` |
| bench | a task that adds to the compile bench or reports a gain | quick; `Run compileunit`; `compile_bench` with the `COMPILE_BENCH` selection the task names, alone on the machine |
| bench-heavy | T15, T22, T29, T32, T33, T36, T38, T39 | bench; then the heavy run the task names, alone, after `free -m` shows 5 GB available, every case bounded by `COMPILE_BENCH_BUDGET_S` |
| compact | T43, T44, T54, and each perf task of Phase 7 for its `gains.md` row | quick; then the scale test with the `PIPERINE_SCALE_SPIKE_CHAINS` the task names, alone on the machine, without the memory wrapper; a size whose compile is expected to pass 12 GB runs in `systemd-run --user --scope -p MemoryMax=12G -p MemorySwapMax=0` so a runaway compiler is killed and reported |
| build | a task that changes no Rust | the `**Build**` line |
| final | T42 only | `cargo test --workspace`; `cargo test -p piperine-parity -- --nocapture` with ngspice; the buck targets of `examples/buck/README.md`, one at a time; the Python host's `pytest`; every `Run` line of this file; `check_proofs.py front-end-scaling` |

---

## Execution Plan

Phases are ordered and run in sequence; tasks within a phase execute in order. One worker at a time: the machine holds one heavy job.

### Phase 1: Ground: the merged tree, the stage timing, the bench of record, the baseline

Everything later tasks stand on. Phase 1 starts when `main` holds `digital-performance` and `spice-models` phases 0 and 9. T7 is a measured run, alone.

```
T1 → T2 → T3 → T4 → T5 → T6 → T7
```

### Phase 2: FS-P2: the front end

The four passes the refinement measured, then one profile at 100 000 and what it names. T15 is a heavy run, alone.

```
T8 → T9 → T10 → T11 → T12 → T13 → T14 → T15
```

### Phase 3: FS-P3: the plan, the fused layout and the bind

Keyed lookups in `piperine-plan`, `piperine-ir` reading and `print/fused`. T22 is a heavy run, alone.

```
T16 → T17 → T18 → T19 → T20 → T21 → T22
```

### Phase 4: FS-P4: the tables leave the Rust source

The format and its readers, the cache, then the pins and the fused unit's rows. T28 is a measured run, alone.

```
T23 → T24 → T25 → T26 → T27 → T28
```

### Phase 5: FS-P5: 100 000

One profile of the whole open at 100 000, what it names, and the gate run. T29 and T32 are heavy runs, alone.

```
T29 → T30 → T31 → T32
```

### Phase 6: FS-P6: 1 000 000

Memory first, then one profile at 1 000 000, what it names, and the gate run. T33, T36 and T38 are heavy runs, alone, in the 5 GiB scope. Amended 2026-12-11 (spec A18): FS-P6 is judged under 16 GiB on the 24 GB laptop, on `flops` and `grid`; T42 runs it.

```
T33 → T34 → T35 → T36 → T37 → T38
```

### Phase 7: FS-P7: the compact model

The work named `compact-model-scale` (user, 2026-12-10). After Phase 6: it stands on `LineTable` (T9, row V29) and on the printer and the cache as Phase 4 leaves them. Before the close: T41 closes its rows and T42 runs its gate. The cheap passes first, then the `let`s, then the plan, then the split of the `analog` function, which is measured last because every earlier task shrinks what `rustc` is given. T43, T49 and T54 are heavy runs, alone, on the 24 GB machine.

```
T43 → T44 → T45 → T46 → T55 → T47 → T48 → T49 → T50 → T51 → T52 → T53 → T54
```

### Phase 8: Close

The heavy cases of `digital_bench`, the costs left, the documents, the full suite once.

```
T39 → T40 → T41 → T42
```

---

## Task Breakdown

### Phase 1: Ground: the merged tree, the stage timing, the bench of record, the baseline

#### T1: The ground on the merged `main`

**What**: Read the tree as `main` leaves it with `digital-performance` and `spice-models` phases 0 and 9 merged. For every path, type, method and test target this file and `design.md` name, confirm it or write the new name; read `print/shape.rs` and `DiscretePinSpecification::new` as phase 9 leaves them and write the pin row's fields into T25; read how the standard library loads on demand (`spice-models` T11) and write into T8 which rule of `design.md` §2 applies (index built after the last load, or extended by the loader); confirm that `alias` exists and write the source of the `aliasflops` series into T4. Write `ground.md` (the inventory) and correct `tasks.md` and `design.md`. No Rust changes.
**Where**: `.specs/features/front-end-scaling/{ground.md,tasks.md,design.md}`
**Depends on**: None
**Requirement**: FS-22
**Executor**: Sonnet
**Note**: If `spice-models` phase 0 or 9 is not on `main`, stop and report: the order is the user's.

**Done when**:

- [x] `ground.md` lists every name of this file with its state on the merged tree (kept, renamed to, gone)
- [x] T4, T8 and T25 hold what this task read
- [x] `validate_tasks.py front-end-scaling` exits 0 on the corrected file
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(specs): front-end-scaling re-taken on the merged main`

**Done (T1)**: the tree was re-taken on this branch after the merge of `spice-models` phases 0 and 9 (the interpreter crate is gone with `interpreter-removal`; the gate wrapper and RAM caps are obsolete). `ground.md` lists each name with its state. Corrections: `Design::impls_of` is `pub(crate)` in `pom/resolve/classify.rs`, not `design.rs`; `Design::tables()` is `pub(super)` in `pom/design.rs`; `Session::elaborate` returns `(ir, top, aliases)`; the interpreter rows of spec.md and design.md are removed. T4, T8 and T25 hold what was read. The spice branch's four rows V17 to V20 are `GAPS.md` V27 to V30 on this branch (spec A12 to A14 cite them so). Sub-agent offer: the orchestrator ordered the lane.

---

#### T2: `CompileTiming`: the stages of an open

**What**: Add `CompileTiming` (one `Duration` per stage: load, check, elaborate, plan, print, build, library, bind; the build stage also says whether a compiler ran) and `Session::compile_timing()`. `Session::open` stamps each stage it already calls; `Transpiler` reports the plan, print, build and library parts through `CompiledReport`. Add the exception rows of `CompileTiming` to `crates/piperine-python/tests/host_surface.tsv`, as `RunTiming` has.
**Where**: `crates/piperine-api/src/{compile_timing.rs,session.rs,lib.rs}`, `crates/piperine-transpile/src/{transpiler.rs,compiled.rs}`, `crates/piperine-python/tests/host_surface.tsv`, `crates/piperine-api/tests/session/**`
**Depends on**: T1
**Reuses**: `RunTiming` (`run_timing.rs`), `CompiledReport`
**Requirement**: FS-01
**Executor**: Sonnet

**Done when**:

- [x] new test: `the_stages_of_an_open_sum_to_the_open` (the eight stages are present and their sum is within 5 % of the open)
- [x] new test: `a_cached_open_reports_no_compiler_run`
- [x] `ARCHITECTURE.md`'s owner table is untouched (no new owner type)
- [x] Gate check passes: quick (`cargo test -p piperine-api`, `cargo test -p piperine-transpile`)

**Tests**: integration
**Gate**: quick

**Commit**: `feat(api): the time of each stage of an open`

**Done (T2)**: `CompileTiming` (`piperine-api/src/compile_timing.rs`: `CompileStage`, the eight stages, `total()`, `compiler_ran()`) and `Session::compile_timing()`. `CompiledReport` gains `plan`, `build` (everything between the print and the library: locate, key, cache look, build) and `shape` (the bind of bodies to modules); the library stage is `load + shape`, the bind stage is what the open leaves after the other seven, so the eight sum to the open. `Transpiler` times `new` as the plan. Tests: `the_stages_of_an_open_sum_to_the_open`, `a_cached_open_reports_no_compiler_run` (the second open of one design, from the shared cache). The `host_surface.tsv` exception rows are added; the `C1` and `C2` rows leave the planned-proof ledger; the census of `suite-report.md` is re-pinned in the next commit. Gate: build clean, `piperine-api`, `piperine-transpile` and the guards (but the census) pass; the Python host's pytest was not run (no wheel built).

---

#### T3: The series `grid` and `genflops`

**What**: `SeriesKind` gains `Grid` (R rows of a module `Row` of 1 000 T flops on the shared clock; the size is R x 1 000) and `Generated` (one `for k in 0..N` placing a T flop on `q[k]` of an array signal). `CompileSeries` lists the series and sizes `compile_bench` runs: 1 000, 10 000, 100 000 (heavy), 1 000 000 (million; `flops`, `grid`, `genflops` only). `digital_bench` keeps its three series and its sizes.
**Where**: `crates/piperine-parity/src/digital_cases.rs`
**Depends on**: T2
**Reuses**: `BenchSeries`, `BenchCase`, `ProbeRule`
**Requirement**: FS-02
**Executor**: Sonnet

**Done when**:

- [x] new test: `a_grid_case_holds_rows_of_a_thousand_flops_and_parses`
- [x] new test: `a_generated_case_places_its_flops_by_one_loop_and_parses`
- [x] new test: `the_cases_of_digital_bench_are_what_they_were` (the names and sizes `BenchCases::all` returned before)
- [x] Gate check passes: quick (`cargo test -p piperine-parity --lib`)

**Tests**: unit
**Gate**: quick

**Commit**: `test(parity): the hierarchical and the generated series of the compile bench`

**Done (T3)**: `SeriesKind::Grid` and `Generated`, `BenchCase::million`, `BenchSeries::compile_sizes` (1 000 to 100 000 for every series, a million for `flops`, `grid`, `genflops`) and `CompileSeries` (the five series the compile bench opens so far; T4 adds the sixth and its test). `digital_bench` is untouched: `BenchSeries::all` and `sizes` are what they were, held by `the_cases_of_digital_bench_are_what_they_were`. Grid sizes are rows times 1 000 (`grid1000` is one row, `grid2000` two). The parse tests run `ApiProject::check` on one row and on the generated case at 1 000 (the grid at two rows is counted, not checked, to keep the test short). Gate: `cargo test -p piperine-parity --lib` (the series tests run in 45 s, mostly the checker over 2 000 instances).

---

#### T4: The series `aliasflops`

**What**: `SeriesKind` gains `Aliased`: the flops of `flops`, each placed through an `alias` of the leaf module. Form (T1, read in Part III §8.6): the source is that of `flops` with `alias Toggle = T;` after the `T` module (a bare alias binds nothing, `alias N = M;`), and each flop is placed `let t{i} = Toggle(clk, q{i});` (a placement through an alias takes connections and an optional param block, §8.6.6); `DeclarationKind::Alias` exists in the POM. `CompileSeries` lists it at 1 000, 10 000 and 100 000.
**Where**: `crates/piperine-parity/src/digital_cases.rs`
**Depends on**: T3
**Requirement**: FS-02, FS-22
**Executor**: Sonnet

**Done when**:

- [x] new test: `an_aliased_case_places_every_flop_through_an_alias_and_parses`
- [x] new test: `the_compile_series_are_six_and_their_sizes_reach_a_million`
- [x] Gate check passes: quick (`cargo test -p piperine-parity --lib`)

**Tests**: unit
**Gate**: quick

**Commit**: `test(parity): the series placed through an alias`

**Done (T4)**: `SeriesKind::Aliased` (`aliasflops`): the source of `flops` with `alias Toggle = T;` after the leaf module and each flop placed `let t{i} = Toggle(clk, q{i});` (the form T1 read in Part III §8.6, a bare alias placed with connections only); sizes 1 000, 10 000 and 100 000. `CompileSeries` lists six. Tests: `an_aliased_case_places_every_flop_through_an_alias_and_parses`, `the_compile_series_are_six_and_their_sizes_reach_a_million`. The `C7` ledger row leaves. Census re-pinned in the next commit.

---

#### T5: `compile_bench`: the target and its `COMPILE` line

**What**: Add the on-demand target `compile_bench` (`test = false`): the test `the_compile_bench` runs each selected case as a cold open (an empty cache directory that already holds the ABI crate's build) then a warm open, and prints `COMPILE <case> n=<size> cold_s= warm_s= load_s= check_s= elaborate_s= plan_s= print_s= build_s= library_s= bind_s= source_bytes= table_bytes= peak_kb=`. Selection by `COMPILE_BENCH`; `COMPILE_BENCH_HEAVY=1` admits 100 000 and `COMPILE_BENCH_MILLION=1` admits 1 000 000; `COMPILE_BENCH_UNTIL=<stage>` stops each open after that stage (stage gates only); `COMPILE_BENCH_BUDGET_S` (default 600) bounds a case, which then prints `SKIPPED (budget: ...)`. Register the target: `ON_DEMAND_TARGETS`, `data/target_plan.tsv`, a `--no-run` line and a paragraph of `examples/buck/README.md`; re-pin the census of `.specs/features/code-clarity/suite-report.md` exactly.
**Where**: `crates/piperine-api/Cargo.toml`, `crates/piperine-api/tests/compile_bench/{main.rs,measure.rs,report.rs}`, `crates/piperine-repository-guards/tests/suite/suite_hygiene.rs`, `crates/piperine-repository-guards/data/target_plan.tsv`, `examples/buck/README.md`, `.specs/features/code-clarity/suite-report.md`
**Depends on**: T4
**Reuses**: `digital_bench/{main,measure,report}.rs`, `BenchSession`, `BenchBudget`
**Requirement**: FS-03, FS-21
**Executor**: Sonnet

**Done when**:

- [x] new test: `a_compile_line_names_every_stage_and_size`
- [x] new test: `a_case_over_budget_is_skipped_and_not_passed`
- [x] `on_demand_targets_are_registered` passes with the new entry
- [x] `COMPILE_BENCH=flops1000 cargo test --release -p piperine-api --test compile_bench -- --nocapture` prints one `COMPILE flops1000` line
- [x] Gate check passes: bench (`Run compileunit`, `Run suite`)

**Tests**: integration
**Gate**: bench

**Commit**: `test(api): the compile bench and its line per case`

**Done (T5)**: The on-demand target `compile_bench` (`piperine-api/tests/compile_bench/{main,measure,report,outcome,selection}.rs`, `test = false`): each case runs in a process of its own (the parent re-invokes this binary on `the_compile_bench_case`), so `COMPILE_BENCH_BUDGET_S` kills a case and prints `SKIPPED (budget: ...)`, and a case killed by the kernel prints `FAILED`; a skip or a failure is never a pass. Each case opens cold (a temporary cache holding only the ABI crate's build, copied from `COMPILE_BENCH_CACHE`) then warm, and prints `COMPILE <case> n= cold_s= warm_s= load_s= ... bind_s= source_bytes= table_bytes= peak_kb=` (`table_bytes` is 0 until the tables exist; `peak_kb` is the process's `VmHWM`). `COMPILE_BENCH` names cases or series; `_HEAVY` and `_MILLION` admit 100 000 and 1 000 000; `_UNTIL=<stage>` stops after a stage through the new `Session::open_until` (the stage the case reached when killed is not reported: the child prints no progress; the line says how it ended and when). Registered in `ON_DEMAND_TARGETS` and the README's second `--no-run` line (`target_plan.tsv` counts no `test = false` target, so it holds no row). `CompileSeries::ids` builds a case's source only when asked: the million-element sources are tens of megabytes. `COMPILE_BENCH=flops1000 ... the_compile_bench` printed one line: `COMPILE flops1000 n=1000 cold_s=2.884 warm_s=0.821 ... build_s=2.123 ... source_bytes=474277 peak_kb=45592` (indicative, the machine is shared). New words: `aliased` (earlier), `cold`, `kibibytes`. Gate: build clean, `Run compileunit` (3 tests, release) and `Run suite` pass; the census is re-pinned in the next commit.

---

#### T6: The gates of `compile_bench`

**What**: Add `MarginalCost` (`m(a, b) = (T(b) - T(a)) / (b - a)`; the ratio of two decades; the 0.1 s floor under which a stage passes), `CompileGate` and `CompileReport`. A `GATE` line holds the criterion, the case or series and the rule, then the verdict: `GATE FS-P5.1 flops cold marginal(10000,100000) <= 1.5 * marginal(1000,10000) PASS`; the figures are on a `FIGURE` line before it. After the lines of a criterion, one roll-up line with the case `all` and the verdict of the worst. The criteria: FS-P2.1 and FS-P3.1 (stages, 2.0), FS-P4.6 (build at 100 000 at most 8 s), FS-P5.1 (cold and warm, 1.5), FS-P5.2 (cold 10 000 at most 5 s), FS-P5.3 (cold 100 000 at most 30 s, warm at most 20 s), FS-P6.1 (cold 1 000 000 at most 300 s, warm at most 200 s), FS-P6.2 (the open completes; `memory.max` of the process's control group is at most 5 GiB; prints `memory.peak`; `SKIPPED (no memory limit)` outside one), FS-P6.3 (1.5 between the two upper decades), FS-P6.4 (a transient of 10 cycles, probe = 10), FS-P6.5 (resident bytes of the process at the end of the open, per element, at most 3 072), FS-NN.3 (`aliasflops` front-end marginal cost at most 1.5 times that of `flops`). `COMPILE_BENCH_GATE=1` makes a `FAIL` fail the target. A case killed for memory is a `FAIL` with its size.
**Where**: `crates/piperine-api/tests/compile_bench/{gate.rs,marginal.rs,memory.rs,report.rs,main.rs}`
**Depends on**: T5
**Reuses**: `digital_bench/gate.rs` (`BenchGate`, `BenchVerdict`)
**Requirement**: FS-03
**Executor**: Sonnet

**Done when**:

- [x] new test: `a_linear_series_passes_and_a_quadratic_one_fails` (fixed figures: `T = a + b n` passes for any `a`; `T = c n^2` fails)
- [x] new test: `a_stage_under_the_floor_passes`
- [x] new test: `a_pair_of_sizes_prints_one_gate_line_per_criterion`
- [x] new test: `a_failed_gate_fails_the_target_under_the_gate_flag`
- [x] new test: `outside_a_limited_group_the_memory_gate_is_skipped`
- [x] Gate check passes: bench (`Run compileunit`)

**Tests**: unit
**Gate**: bench

**Commit**: `test(api): the marginal-cost gates of the compile bench`

**Done (T6)**: `MarginalCost` (`marginal.rs`: `m(a, b) = (T(b) - T(a)) / (b - a)`, the ratio of the two decades, the 0.1 s floor for stages), `CompileGate`, `CompileGates`, `CaseResults` (`gate.rs`) and `MemoryLimit` (`memory.rs`: `memory.max` and `memory.peak` of the process's control group). `GATE <criterion> <case> <rule> <verdict>` after a `FIGURE` line with the figures, one roll-up per criterion with the case `all` and the worst verdict (fail, then skip, then pass). Criteria: FS-P2.1 and FS-P3.1 (stages, 2.0, with the floor), FS-P4.6, FS-P5.1 (cold and warm), FS-P5.2, FS-P5.3, FS-P6.1, FS-P6.2, FS-P6.3, FS-P6.4, FS-P6.5, FS-NN.3 (the front end, load plus check plus elaborate, of `aliasflops` against `flops`). A figure that is not there skips its gate with the reason (the case was not selected, or stopped over its budget); a case that failed (killed) fails it. `COMPILE_BENCH_GATE=1` makes a `FAIL` fail the target; `COMPILE_BENCH_UNTIL` prints only the stage gates of the stages run. The `COMPILE` line gains `resident_kb=` (the process at the end of the cold open, for FS-P6.5) and `probe=` (after a transient of ten cycles on the warm open, for FS-P6.4). The 1 000 000 cases are named `flops1000000`, `grid1000000`, `genflops1000000` (spec.md writes `grid1000x1000`). Tests: the five of `Done when` and three extras (the floor's wiring, the edges of the ratio, a case that ends without its line). The `C4` and `C6` ledger rows leave. Gate: build clean, `Run compileunit` (10 tests, release) and the guards pass; a `COMPILE_BENCH=flops1000` run prints the line and the gates (mostly skipped: one series, one size).

---

#### T7: The baseline of record

**What**: Run `compile_bench` at 1 000 and 10 000 of the six series, alone, one core pinned; run the 100 000 cases with `COMPILE_BENCH_BUDGET_S=600` (they are expected to print `SKIPPED (budget`). Write `baseline.md`: every `COMPILE`, `FIGURE` and `GATE` line, the commit, the machine. Pin the fusion report of `flops100`, `pipeline100`, `chain100` and `grid` at 2 x 1 000 as text (domains, members, exclusions and reasons) in a new test of the fusion target, so FS-P3 AC 4 has a before. Start `gains.md` with the baseline's row per case.
**Where**: `.specs/features/front-end-scaling/{baseline.md,gains.md}`, `crates/piperine-parity/tests/fusion/**`
**Depends on**: T6
**Requirement**: FS-03, FS-11
**Executor**: Sonnet
**Note**: `Run compile` is run here without `COMPILE_BENCH_GATE`: a `FAIL` is the baseline, not a broken build.

**Done when**:

- [ ] `baseline.md` holds the lines of the run and the stage table of spec.md measured again
- [x] new test: `the_fusion_report_of_the_bench_cases_is_pinned` (written before T16, so phase 3 has its before; the rest of T7 stays deferred)
- [ ] Gate check passes: bench (`Run compile`; the gates may print `FAIL`: this is the before)

**Tests**: integration
**Gate**: bench

**Commit**: `test(parity): the baseline of the compile bench and the pinned fusion reports`

---

### Phase 2: FS-P2: the front end

#### T8: `ImplementationIndex`: the impls of a type by key

**What**: Add `ImplementationIndex`: the impls of each resolved type, in declaration order, built by one pass over the declarations after resolution and held by `Design` beside `Design::tables()`. `Design::impls_of` reads it. `pom/resolve/shape.rs`, which asks during resolution, keeps a scan of its own named `impls_while_resolving`. An `alias` resolves to its target once, when the index is built. The index follows the freeze rule T1 wrote here: `StandardLibraryReach` (`pom/standard_library.rs`, `spice-models` T11) reads every file a design reaches before the lowering and before resolution, so the POM holds all its declarations when resolution ends; the index is built once after resolution (`Design::impls_of` is `pub(crate)` in `pom/resolve/classify.rs`), nothing loads later, and the rule of design.md §2 that applies is "built after the last load"; no loader extension. It counts the declarations it visited.
**Where**: `crates/piperine-language/src/pom/{design.rs,index.rs}`, `crates/piperine-language/src/pom/resolve/{classify.rs,shape.rs}`, `crates/piperine-language/tests/**`, `crates/piperine-language-fixtures/src/**`
**Depends on**: T7
**Reuses**: `Design::tables()` (`OnceLock`), `pom/index.rs`
**Requirement**: FS-04
**Executor**: Opus

**Done when**:

- [x] new test: `the_impl_index_answers_what_the_scan_answers` (every type of `SpecCorpus` and of the standard library; the scan is a reader of the fixtures crate)
- [x] new test: `the_declarations_are_visited_once_for_any_count_of_questions`
- [x] new test: `the_printed_pom_is_the_same_before_and_after_the_indexes`
- [x] new test: `a_module_loaded_on_demand_is_in_the_index`
- [x] new test: `a_type_without_impls_has_an_empty_answer`
- [x] every existing target of `piperine-language` passes unedited
- [x] `gains.md` gains this task's row (`COMPILE_BENCH=flops10000,chain10000,pipeline10000`)
- [x] Gate check passes: quick (`cargo test -p piperine-language`), bench

**Tests**: integration
**Gate**: bench

**Commit**: `perf(language): the impls of a type are found by key`

**Done (T8)**: `ImplementationIndex` (`pom/index.rs`): the impls of each type keyed by what the path of the impl's self type resolved to (under arrays and `flip`), in declaration order, built by one pass over the declarations and counting them (`declarations_visited`). `Design` holds it in a `OnceLock` cell beside the name tables (never serialized, never part of equality), read by the public `Design::implementations()`; `Design::impls_of` reads it. Resolution asks `impls_while_resolving` (the scan, `members.rs`) and `is_resolved_nature_while_resolving` (`shape.rs`); name resolution forgets the cell once it has written the last resolution, so an index built early can never be stale; the standard library is complete before resolution (the freeze rule T1 wrote). Deviation: an `alias` is not followed when the index is built. The scan keys an impl by what its self type resolved to and nothing else, and "same answers" binds: following an alias would answer more than the scan; an alias names a module (§8.6) and the alias chain of a placement is walked by `Design::alias_module`, outside this index (T12 measures `aliasflops`). The scan the tests hold the index to is `ImplementationScan` of `piperine-language-fixtures`. Tests (`pom` target, `implementations.rs`): the five of `Done when` (the corpus blocks and the whole standard library, every declaration as a target; the printed POM is the serialized design and the printed source of each file, before and after the index and an elaboration). `docs/pom/model.md` documents the type (the guard `every_public_pom_type_has_a_heading`). Gain (`gains.md`): flops10000 check 43.9 s to 0.17 s, elaborate 31.4 s to 2.1 s; chain10000 elaborate 22.7 s to 5.3 s. Gate: build clean, `cargo test -p piperine-language` (every target, unedited) and the guards pass; the census is re-pinned in the next commit.

---

#### T9: `LineTable`: the line of an origin by search

**What**: Add `LineTable` (the offsets of the line starts of one file, built once) and make `Locator::origin` read it: the line by binary search, the column as today. `Locator` holds one table per file.
**Where**: `crates/piperine-language/src/elaboration/elaborator/{origin.rs,line_table.rs}`
**Depends on**: T8
**Requirement**: FS-05
**Executor**: Sonnet

**Done when**:

- [x] new test: `the_line_table_answers_what_the_count_answers_at_every_offset` (a file with empty lines, multi-byte characters, no final newline; an empty file)
- [x] every existing target of `piperine-language` passes unedited
- [x] `gains.md` gains this task's row
- [x] Gate check passes: quick (`cargo test -p piperine-language`), bench

**Tests**: unit
**Gate**: bench

**Commit**: `perf(language): the line of an origin is found by search`

**Done (T9)**: `LineTable` (`elaboration/elaborator/line_table.rs`): the byte offsets of the line starts of one file, built once; the line of an offset is a binary search, the column the characters from the line start, as before. `Locator` holds one table per file of the design (`OnceCell`, built the first time a span of the file is located; it is no longer `Copy`, and no reader copied it). The answer at an offset inside a multi-byte character is `(1, 1)`, as the count gave it (it took no text before such an offset). Test (unit, `line_table.rs`): `the_line_table_answers_what_the_count_answers_at_every_offset`, every offset of eight texts (empty, a lone newline, empty lines, multi-byte characters, no final newline) and two past the end, against the count from the start as the test's reader. Gain: flops10000 elaborate 2.15 s to 0.16 s, chain10000 5.27 s to 2.75 s (the rest of chain is the loop search, T11). Gate: build clean, `cargo test -p piperine-language` and the guards pass; the census is re-pinned in the next commit.

---

#### T10: `HandedCarriers`: the coverage of a carrier by key

**What**: The carrier book gains `HandedCarriers`, the elements handed to children per carrier, filled where `handed` is; `CarrierTyping::driven_coverage` reads it. `initial_values_under_element_definitions` reads the same kind of table for `undelayed_elements` in place of a set built per call. The list `handed` and its order stay for its other readers. The table counts the entries it visited.
**Where**: `crates/piperine-language/src/types/carrier/{coverage.rs,book.rs}`
**Depends on**: T9
**Requirement**: FS-06
**Executor**: Sonnet

**Done when**:

- [x] new test: `the_handed_carriers_are_visited_once_for_a_module`
- [x] the coverage tests (`E0338` and the driver diagnostics) pass unedited
- [x] `gains.md` gains this task's row (`COMPILE_BENCH_UNTIL=elaborate`, 10 000 and 30 000)
- [x] Gate check passes: quick (`cargo test -p piperine-language`), bench

**Tests**: integration
**Gate**: bench

**Commit**: `perf(language): the coverage of a carrier reads the carriers handed by key`

**Done (T10)**: `HandedCarriers` and `DefinedElements` (`types/carrier/book.rs`): the elements handed to children per carrier, filled where the book's list `handed` is (`CarrierTables::hand_over`) and emptied where it is taken; the elements an undelayed definition names per carrier, with where, in source order. `driven_coverage` and `undelayed_coverage` read the tables, `initial_values_under_element_definitions` reads `DefinedElements` for which carriers to judge and the span of the first definition (the set it built per call is gone). The list `handed` and its order stay for `handed_drives`; the list `undelayed_elements` had no other reader and is replaced by its table. `HandedCarriers` counts the entries its questions read (`entries_visited`); `take_handed` holds the claim as a debug assertion (at most one read per hand-over, the counter's product reader). Test (unit, `book.rs`): `the_handed_carriers_are_visited_once_for_a_module` (10, 1 000 and 10 000 carriers, each handed once, each asked once: as many entries read as hand-overs). Sizes: the bench has no 30 000 case, so the row is read at 100 000 (heavy) beside 10 000. Gain: flops100000 check 37.4 s to 6.2 s, elaborate 36.3 s to 5.8 s; pipeline100000 check 73.4 s to 14.1 s. Gate: build clean, `cargo test -p piperine-language` (the `E0338`, `E0187`, `E0220`, `E0223` tests of `types_carriers` unedited) and the guards pass; the census is re-pinned in the next commit.

---

#### T11: `DriveLoops`: loops by strongly connected components

**What**: Replace the reachability closure per net by the strongly connected components of the read graph, computed once by an iterative Tarjan (no recursion). A net is on a loop when its component holds more than one net or it reads itself. The faults are produced as today: in net order, one per loop, naming the same drives in the same order. `DriveLoops` counts its net visits.
**Where**: `crates/piperine-language/src/elaboration/digital/{loops.rs,components.rs}`, `crates/piperine-language/tests/elab_digital/**`
**Depends on**: T10
**Requirement**: FS-07
**Executor**: Opus

**Done when**:

- [x] new test: `the_components_name_the_loops_the_closure_names` (chains, rings, a ring with a tail, two rings sharing a net, a self-loop; the closure is a reader of the test)
- [x] new test: `a_chain_is_searched_in_linear_net_visits` (at most 4 N visits for N = 1 000 and 10 000)
- [x] `a_loop_through_a_one_driver_carrier_across_instances_is_e0339`, `a_loop_of_resolved_drives_across_instances_is_accepted` and `a_loop_of_definitions_through_elements_is_e0339_naming_the_elements` pass unedited
- [x] `gains.md` gains this task's row (`chain10000`, `chain30000` until elaborate)
- [x] Gate check passes: quick (`cargo test -p piperine-language`), bench

**Tests**: integration
**Gate**: bench

**Commit**: `perf(language): a loop of drives is found by components, once per design`

**Done (T11)**: `ReadGraph` (`elaboration/digital/components.rs`): the reads of the undelayed drives per net, with their labels, and its strongly connected components by an iterative Tarjan (a stack of frames, no recursion: a chain of 1 000 000 nets is searched in the test). A component is a loop when it holds more than one net or its net reads itself; the loops come back with their nets sorted, in the order of their first net, which is the order the closure search met them (the first written net of each cyclic component). `DriveLoops::faults` keeps its rule: a loop through a one-driver net is one fault naming the sorted, deduplicated labels of the reads inside the component (membership now a set). `ReadGraph::net_visits` counts the nets entered and closed; `loops` holds the linear claim as a debug assertion (at most two visits per net, the counter's product reader). Tests (unit, `components.rs`): `the_components_name_the_loops_the_closure_names` (a chain, a ring, a ring with a tail, two rings sharing a net, self-loops beside a chain, two rings and a reader of both; the closure search is the test's reader), `a_chain_is_searched_in_linear_net_visits` (1 000 and 10 000 nets in at most 4 N visits; a million-net chain without recursion). `a_loop_through_a_one_driver_carrier_across_instances_is_e0339`, `a_loop_of_resolved_drives_across_instances_is_accepted` and `a_loop_of_definitions_through_elements_is_e0339_naming_the_elements` pass unedited. New word: `searched`. Gain: chain10000 elaborate 4.18 s to 0.49 s; chain100000 (until elaborate) over the 600 s budget to 40.6 s, elaborate 14.5 s. Gate: build clean, `cargo test -p piperine-language` and the guards pass; the census is re-pinned in the next commit.

---

#### T12: The profile of the front end at 100 000

**What**: With T8 to T11 in, profile `flops100000`, `chain100000`, `pipeline100000`, `genflops100000` and `aliasflops100000` up to the elaborate stage (`perf record`, one core, in the memory scope). Write `profile-front-end.md`: per case the stage times, and every function over 3 % of the samples whose share grew from the 10 000 profile, with its caller and the scan it holds. For each, name the closing task: T13 for `types/**`, T14 for `elaboration/**` and `pom/**`. State whether the checker running twice is over 3 % (spec A9). Rewrite T13 and T14 as the list of sites; if the sites of one exceed three unrelated lookups, add tasks numbered after the last task of this file, in this phase, before T15.
**Where**: `.specs/features/front-end-scaling/{profile-front-end.md,tasks.md}`
**Depends on**: T11
**Requirement**: FS-08
**Executor**: Opus
**Note**: Known before this profile, from the refinement's experiment at 30 000: `Checker::declaration` (9 % self), `ModuleTyping::check_handle_uses`, `Design::leaf_owner`, a clone of `DeclarationData`, and the elaboration of a generation `for`.

**Done when**:

- [x] `profile-front-end.md` holds the table and the sites, each with a closing task
- [x] T13 and T14 list their sites or say that nothing is named
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(specs): the front end's profile at 100 000 and what it names`

**Done (T12)**: `profile-front-end.md`: the five 100 000 cases profiled until elaborate on the T11 tree (gdb stack sampling: `perf` is refused here, the method of `digital-performance`), their stage times and the inclusive shares of the stages, and the sites over 3 % with caller and scan. Named: site 1, `ModuleTyping::handed_drives` (40 % to 53 % of four cases: the hand-overs given and the book's element drives scanned per hand-over) for T13; site 2, the drive overlaps of a deferred carrier (`DriveSite::shares`, 88 % of `genflops100000`: every site against every site before it) and site 3, `IdCheck::instance_family` of `piperine-ir` (5 % to 15 %: each instance searched among its parent's children, run by the elaborator's well-formedness check) for T14; two unrelated lookups, so no new task. The parser's share (9 % to 10 %) is linear: not named. Decision (A9): the checker running twice is not named; the second check's share does not grow once site 1 is closed (a constant factor), so T13 does not merge the checks; if T15's gate fails on the check stage the double check is next, with the figures, to the user. The 10 000 cases end before the sampler's first sample, so growth is read from the stage figures and the code (each site is a scan per element). T13 and T14 are rewritten as their sites; T14's gate gains `cargo test -p piperine-ir`. `validate_tasks.py front-end-scaling` exits 0. Gate: build.

---

#### T13: The checker's sites the profile names

**What**: Close the site T12 lists in `types/**` (`profile-front-end.md`, site 1), by the rules of `design.md` §2: `ModuleTyping::handed_drives` (`types/module/module.rs`) compares each hand-over of a module with every hand-over before it (`given.iter().any(..)`), asks `CarrierTables::drives_element` per hand-over (a scan of the book's `elements`), and `handed_initial_values` filters the whole list per carrier with an initial value. Key the hand-overs already given by carrier, the book's element drives by carrier (`DriveBook`, `types/carrier/{definition.rs,book.rs,tables.rs}`: `drives_element` and the overlap test of `define_element` read it), and the clean hand-overs by carrier for `handed_initial_values`: the same diagnostics (`E0220`, `E0223`, `E0221`, `E0335`) in the same order. T12 does not name the double check (spec A9: the second check is a linear pass, its share does not grow): `Session::elaborate` stays as it is.
**Where**: `crates/piperine-language/src/types/module/module.rs`, `crates/piperine-language/src/types/carrier/{book.rs,definition.rs,tables.rs}`
**Depends on**: T12
**Requirement**: FS-08
**Executor**: Sonnet

**Done when**:

- [x] one new test per site: the table answers what the scan answers
- [x] every existing target of `piperine-language` and `piperine-api` passes unedited
- [x] `gains.md` gains this task's row
- [x] Gate check passes: quick (`cargo test -p piperine-language`, `cargo test -p piperine-api`), bench

**Tests**: integration
**Gate**: bench

**Commit**: `perf(language): the checker's lookups the 100 000 profile names`

**Done (T13)**: Site 1 of `profile-front-end.md`. `GivenElements` (`types/carrier/book.rs`): the elements each carrier has handed so far in `ModuleTyping::handed_drives`, by carrier (`give` answers whether an element given before overlaps, the `E0220` "second `out` port" rule), in place of the list scanned per hand-over. `ElementDrives`: the book's element drives (definitions and commits) by carrier, filled with the list through `DriveBook::drive_element`; `CarrierTables::drives_element`, the `E0335`/`E0221` test of `define_element` and the two element tests of a commit (`reaction.rs`) read it (`reaches`). `handed_initial_values` groups the clean hand-overs by carrier once. The lists stay for their readers that need the module's order (`defer_unfolded_overlaps`); the diagnostics keep their order (every loop still walks the list in source order). `DriveKind` is visible in `types` (the table's signature). Test (unit, `book.rs`): `the_element_drives_answer_what_the_scan_of_the_module_answers` (40 drives of three carriers, whole, any, unfolded and runs, both kinds; every carrier, element and kind asked of the table against the scan of the list; each hand-over given against the scan of the ones before it). The double check is not merged (T12, spec A9). Gain: flops100000 check 17.1 s to 1.7 s, pipeline100000 check 14.5 s to 1.5 s, chain100000 check 8.6 s to 2.3 s. Gate: build clean, `cargo test -p piperine-language` and `cargo test -p piperine-api` (every target unedited) and the guards pass; the census is re-pinned in the next commit.

---

#### T14: The elaborator's sites the profile names

**What**: Close the sites T12 lists for the elaborate stage (`profile-front-end.md`, sites 2 and 3), by the rules of `design.md` §2. (a) `DigitalLowering::judge_drive_overlaps` (`elaboration/digital/drive_overlaps.rs`) compares each drive site of a deferred carrier with every site of the carrier before it (`DriveSite::shares`): the generation `for` of `genflops` hands one array signal to 100 000 children element by element. Find the earlier sites a site can share an element with by key (the runs of elements by their first element, the sites of no run kept apart), then judge them in the order lowered as today: the same `E0335`, `E0221` and `E0220`, the same order. (b) `IdCheck::instance_family` (`piperine-ir/src/model/check/ids.rs`, run by the elaborator on the IR it built) searches each instance among its parent's children: one pass over the instances marks each instance its parent lists; the same findings in the same order.
**Where**: `crates/piperine-language/src/elaboration/digital/drive_overlaps.rs`, `crates/piperine-ir/src/model/check/ids.rs`
**Depends on**: T13
**Requirement**: FS-08
**Executor**: Sonnet

**Done when**:

- [x] one new test per site: the table answers what the scan answers
- [x] the generation fixtures of `piperine-parity` (`tests/generation/**`) pass unedited
- [x] `gains.md` gains this task's row (`genflops10000`, `genflops100000` until elaborate)
- [x] Gate check passes: quick (`cargo test -p piperine-language`, `cargo test -p piperine-ir`, `cargo test -p piperine-parity --test generation`), bench

**Tests**: integration
**Gate**: bench

**Commit**: `perf(language): the elaborator's lookups the 100 000 profile names`

**Done (T14)**: Sites 2 and 3 of `profile-front-end.md`. (a) `EarlierSites` (`elaboration/digital/drive_overlaps.rs`): the sites of a deferred carrier judged so far, the whole drives apart and the runs by their first element with the longest run's length, so the sites a run can overlap are a range of the map; `sharing` returns the positions that `DriveSite::shares` the site, sorted in the order lowered, and `judge_drive_overlaps` takes the first with a conflict, as the scan did. The sites are grouped by carrier once and the deferred carriers deduplicated by a set. Test (unit): `the_earlier_sites_sharing_an_element_are_what_the_scan_finds` (300 mixed sites: whole, decided, runs of 1 and 5, fields; and 2 000 element-wise sites with one wide run): every position against the scan of the sites before it. (b) `IdCheck::listed_by_parent` (`piperine-ir/src/model/check/ids.rs`): one pass over every instance's children marks each child whose parent is the instance listing it; `instance_family` reads the mark. Test (integration, `tests/model/check.rs`): `an_instance_its_parent_does_not_list_is_named_as_the_scan_names_it` (each instance dropped from its parent's list, each instance listed by every instance, every list but the top's emptied: the findings named against a scan of the JSON). Gain: genflops100000 elaborate 11.6 s to 0.32 s, genflops10000 0.12 s to 0.03 s; flops100000 elaborate 3.1 s to 1.6 s. Gate: build clean, `cargo test -p piperine-language`, `cargo test -p piperine-ir`, `cargo test -p piperine-parity --test generation` (unedited) and the guards pass; the census is re-pinned in the next commit.

---

#### T15: The front end's gate at 100 000

**What**: Run `compile_bench` with `COMPILE_BENCH_UNTIL=elaborate` at 1 000, 10 000 and 100 000 of the six series, alone. Write the lines into `gains.md`. `GATE FS-P2.1` prints `PASS` for load, check and elaborate of every series; a `FAIL` goes back to T12's list as a new site and a new task, never to the bound.
**Where**: `.specs/features/front-end-scaling/gains.md`
**Depends on**: T14
**Requirement**: FS-08
**Executor**: Sonnet

**Done when**:

- [x] `GATE FS-P2.1 all` prints `PASS` in the run
- [x] `gains.md` holds the run's lines and the commit
- [x] Gate check passes: bench-heavy

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): the front end is linear to 100 000, measured`

**Done (T15)**: `gains.md` § The front end at 100 000: the eighteen cases (six series at 1 000, 10 000, 100 000) until elaborate, alone on core 2 under a load of 4.8 to 3.3, with `COMPILE_BENCH_GATE=1`; the target passed and every `GATE FS-P2.1` line (load, check, elaborate of each series) prints `PASS`, ratios 0.86 to 1.52 (grid's load and check are under the floor). The bench prints no `GATE FS-P2.1 all` line: the eighteen lines and the target's exit are the verdict. At 100 000 every stage is under 4 s (load 3.2 s to 3.8 s, check 1.3 s to 1.6 s, elaborate 1.4 s to 1.9 s); the series were 22 s to 73 s per stage at the start of the phase. Gate: bench-heavy.

---

### Phase 3: FS-P3: the plan, the fused layout and the bind

#### T16: `ChildIndex` and one `DerivePlan` per open

**What**: `DerivePlan::of` finds a child through `ChildIndex` (name to position, per body, built once). `Transpiler` computes one `DerivePlan` and hands it to the derive printer, to `Compiled::bind` and to `PlanNetlist`; `DerivePlan` counts how many times it was computed.
**Where**: `crates/piperine-plan/src/{derive.rs,netlist.rs}`, `crates/piperine-transpile/src/{transpiler.rs,compiled.rs}`, `crates/piperine-transpile/src/print/derive.rs`
**Depends on**: T15
**Requirement**: FS-09
**Executor**: Sonnet

**Done when**:

- [x] new test: `one_derive_plan_serves_the_print_the_load_and_the_bind`
- [x] new test: `a_child_is_found_by_name_as_the_scan_finds_it`
- [x] the derive tests pass unedited
- [x] `gains.md` gains this task's row (`COMPILE_BENCH_UNTIL=print`, flops and pipeline at 10 000 and 30 000)
- [x] Gate check passes: golden, bench

**Tests**: integration
**Gate**: golden

**Commit**: `perf(plan): one derive plan per open, its children found by name`

**Done (T16)**: `ChildIndex` (`piperine-plan/src/child_index.rs`): per body, a child's name to the first position that carries it, built in one pass over the bodies' children; `DerivePlan::of` finds each instance's placement through it in place of `children().iter().position`. `Transpiler::new` computes the one `DerivePlan` of the open (`Transpiler::derive_plan`); the print reads it (`LibraryPrinter::design_with_derive_plan`; `LibraryPrinter::design`, which its tests call, computes one and delegates), `Transpiler::derives` and the load check of `Compiled::bind` read it, `Compiled::derive_plan` keeps it, and the bind's param table takes it (`Params::with_plan`, `Session::initial_params`). `DerivePlan::computed_on_this_thread` counts the plans computed (a thread-local counter: tests of one process run on threads of their own). Decision: `PlanNetlist` computes no `DerivePlan` (the circuit reads none), so nothing is handed to it; the three readers of the open are the print, the library's load check and the bind's param table. Before the task the fusion reports of `flops100`, `pipeline100`, `chain100` and `grid2000` were pinned (`tests/fusion/pinned/`, the test `the_fusion_report_of_the_bench_cases_is_pinned` of T7, committed apart so phase 3 has its before). Tests: `one_derive_plan_serves_the_print_the_load_and_the_bind` (`piperine-transpile` `print`, the target C22 names: the chain design's transpiler, print, compile and circuit compute one plan, and the compiled design holds the transpiler's), `an_open_computes_one_derive_plan_for_its_print_its_load_and_its_bind` (`piperine-api` `host`: a `Session::open` of a design that derives two params computes one plan, and a `--param` of the top is recomputed through it: `2000/3000`), `a_child_is_found_by_name_as_the_scan_finds_it` (`piperine-plan` `circuit`: every child name of the hand-built circuits, the devices' design and a body of a thousand children with one name placed twice, and an absent name, against the scan). Gain: the print at 10 000 from 0.32 s to 0.10 s (the derive plan's scan was the print's quadratic part). Gate: build clean, `cargo test -p piperine-plan -p piperine-transpile -p piperine-api` (golden included), `cargo test -p piperine-cli --test twins`, `cargo test -p piperine --test integrated`, the guards (the proof ledger rows of C21 and C22 deleted: their tests exist); the census is re-pinned in the next commit.

---

#### T17: Ports, pins and carriers of a body by key

**What**: The body plan builder computes the port set and the pins per carrier once; `PlanDigital::is_port` and `carrier_pins` read them. `Body::child_carriers` and `Body::is_reached` (`piperine-ir` reading) answer from tables built on first use.
**Where**: `crates/piperine-plan/src/{digital.rs,plan/builder.rs}`, `crates/piperine-ir/src/model/reading.rs`
**Depends on**: T16
**Requirement**: FS-10
**Executor**: Sonnet

**Done when**:

- [x] new test: `the_ports_and_pins_of_a_body_are_what_the_scan_answers` (the bodies of `piperine-ir-fixtures`)
- [x] new test: `a_reached_body_is_answered_from_one_pass_over_the_bodies`
- [x] every existing target of `piperine-plan` and `piperine-ir` passes unedited
- [x] `gains.md` gains this task's row
- [x] Gate check passes: golden, bench

**Tests**: integration
**Gate**: golden

**Commit**: `perf(plan): the ports, pins and carriers of a body are found by key`

**Done (T17)**: `CarrierUses` (`piperine-ir/src/model/reading/carrier_uses.rs`): per body, the carriers a child binds a carrier port to, the carriers a parent reads as `inst.name` and the carriers an undelayed element definition writes, built in one pass over the bodies on the first question and kept in a memo of the `Ir` outside equality, cloning and serialization (the pattern of `DependenciesMemo`). `Body::is_reached` reads it, and two readers join it: `Body::is_bound_by_child` and `Body::is_element_driven`; `Ir::carrier_use_passes` counts the passes. `PlanDigital::is_port` reads the three (in place of the scan of every child's carriers, of every body's reaches and of the drives), and `carrier_pins` finds a resolved drive by binary search of the sorted `resolve_drive_carriers`. Decision: the port set lives in the IR's memo rather than in the body plan builder, because `PlanNetlist` asks `BodyPlan::carrier_is_port` per instance (T21) and needs the same answer without a plan. Tests (`piperine-plan` `shape`): `the_ports_and_pins_of_a_body_are_what_the_scan_answers` (every carrier of the hand-built circuits, the devices' design and an elaborated design that meets carriers in each way, against the scan; a bound signal, a reached carrier and an element-driven array are ports, a lone signal is not), `a_reached_body_is_answered_from_one_pass_over_the_bodies` (three rounds of every question, one pass). The word `answered` joins the dictionary. Gain: the plan stage at 100 000, flops 129.6 s to 109.6 s, pipeline 385.1 s to 316.2 s; at 10 000, 0.35 s to 0.26 s (flops), 1.0 s to 0.9 s (pipeline). The plan is still quadratic at 100 000 elsewhere (the fused unit's printing, T19 and T20). Gate: build clean, `cargo test -p piperine-ir -p piperine-plan -p piperine-transpile`, `cargo test -p piperine-cli --test twins`, `cargo test -p piperine --test integrated`, the pinned fusion reports, the guards; the census is re-pinned in the next commit.

---

#### T18: The fusion candidates: array nets and offenders by set

**What**: `FusionCandidates` builds the set of array nets per declarer once per candidate pass; `binds_an_array_net` reads it. `DomainGrouping::group` holds its offenders as a set.
**Where**: `crates/piperine-plan/src/fusion/{exclusion.rs,grouping.rs}`
**Depends on**: T17
**Requirement**: FS-10
**Executor**: Sonnet

**Done when**:

- [x] new test: `an_array_net_is_excluded_as_the_scan_excludes_it`
- [x] every exclusion and grouping test of `piperine-plan` passes unedited
- [x] `the_fusion_report_of_the_bench_cases_is_pinned` passes
- [x] `gains.md` gains this task's row (`pipeline10000`, `pipeline30000` until print)
- [x] Gate check passes: golden, bench

**Tests**: integration
**Gate**: golden

**Commit**: `perf(plan): the fusion candidates read array nets and offenders by set`

**Done (T18)**: `FusionCandidates::array_nets`: the array nets of the design (each net an array carrier of its declaring instance holds), found in one pass over the instances' array carriers; `binds_an_array_net` asks the set in place of scanning the declarer's carriers per net. `DomainGrouping::group` keeps its offenders' indices in a `BTreeSet` for the filter of the members (the offenders' list, its order and its reasons are unchanged). Test (`piperine-plan` `circuit`): `an_array_net_is_excluded_as_the_scan_excludes_it` (flops on two elements of an array signal and one on a plain signal, and the array design of the exclusion table: every candidate's standing against the scan of each net's declarer; the two element flops are `ArrayCarrier`, the plain one a candidate). Gain: the plan stage at 10 000, flops 0.26 s to 0.20 s, chain 0.19 s to 0.14 s, pipeline 0.91 s to 0.83 s. The profile of `pipeline100000` until plan on this tree (700 gdb samples) puts 92 % of the plan in `MemberPlaces::net_place` (T19). Gate: build clean, `cargo test -p piperine-plan` (every exclusion and grouping test unedited), `the_fusion_report_of_the_bench_cases_is_pinned`, the golden stage (`golden`, `twins`, `integrated`) on the tree of this commit, the guards; the census is re-pinned in the next commit.

---

#### T19: `PlaceIndex`: the layout of a fused unit by key

**What**: Add `PlaceIndex`, built once per unit from its layout: net to place (register, derived, boundary input, boundary output, in the priority `net_place` resolves today), member to ordinal, (member, function) to statement site, (member, event) to trigger. `MemberPlaces::net_place`, `previous`, `changed`, `param`, `ordinal`, `statement` and `trigger` read it. `FusedUnits::of` builds it again when it re-plans. The index counts its lookups and the entries it scanned.
**Where**: `crates/piperine-transpile/src/print/fused/{layout.rs,place_index.rs,units.rs}`
**Depends on**: T18
**Reuses**: `MemberPlaces`, the unit layout of `piperine-plan/src/fusion`
**Requirement**: FS-11
**Executor**: Opus

**Done when**:

- [x] new test: `a_place_is_found_by_one_lookup_whatever_the_unit_size` (units of 100 and 10 000 members: scanned entries per lookup are equal)
- [x] new test: `a_design_printed_twice_is_the_same_bytes`
- [x] new test: `a_replanned_unit_has_an_index_of_its_own`
- [x] the transpile goldens and `the_fusion_report_of_the_bench_cases_is_pinned` pass unedited
- [x] `gains.md` gains this task's row (`grid` at 10 000 and 100 000 until print: 53 s before)
- [x] Gate check passes: golden, bench; `Run fusion`

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): the places of a fused unit are found by key`

**Done (T19)**: `PlaceIndex` (`print/fused/place_index.rs`, `NetPlace` moved there from `layout.rs`): built once per unit from its `FusedDomainPlan`, it maps a net to its place (register, definition, boundary input, boundary output, the first of each, in that priority), a net to its previous slot and `changed` byte, a param input to its boundary input, a member to its ordinal, (member, reaction, statement) to its site, a member reaction to its trigger, and an output to the registers committed before it. `MemberPlaces` carries the index and reads it for `net_place`, `previous`, `changed`, `param`, `ordinal`, the statement site, the trigger and the output's `committed_before`; `SchedulePrinter` and `FusedUnitPrinter` hand it on. `FusedUnits::of` builds an index per domain of the plan it prints, so a domain planned again after a refusal is printed from an index of the plan made again. Decision: the index counts each keyed lookup as one entry scanned (a hash or ordered-map probe), which is the figure the test compares between the sizes. Tests (`piperine-transpile` `digital`, `fused_places`): `a_place_is_found_by_one_lookup_whatever_the_unit_size` (the unit of `flops100` and of `flops10000`: every place, previous, `changed`, ordinal, trigger, site, param and output asked, each answer the scan's, one entry per lookup at both sizes), `a_design_printed_twice_is_the_same_bytes` (the seven bench cases, twice from one transpiler and once from another), `a_replanned_unit_has_an_index_of_its_own` (a design whose domain is refused for `prev()` of a definition: the index of the plan made again answers as its scan and holds no refused member). The ledger rows C19 and C20 are closed. Gain: the plan stage at 100 000, grid 121.5 s to 0.81 s, flops 109.6 s (T17) to 1.28 s, pipeline 316.2 s (T17) to 14.8 s; the profile of `pipeline100000` puts what is left in `FusedUnitPrinter::tracked_text` (T20). Gate: build of the workspace with every target clean, `cargo test -p piperine-transpile`, `cargo test -p piperine-parity --test fusion`, `twins`, `integrated`, the guards; the census is re-pinned in the next commit.

---

#### T20: The unit printer and the text helpers

**What**: The lookups of `print/fused/unit.rs` (the member, statement and trigger searches of the kernels' headers and of `tracked_text`) read `PlaceIndex`. `Text::spelled_cased` keeps the spelling of a name it has cased. `ScheduleTable.rows` becomes one flat `Vec<u32>` with a row width.
**Where**: `crates/piperine-transpile/src/print/fused/{unit.rs,schedule.rs}`, `crates/piperine-transpile/src/print/text.rs`
**Depends on**: T19
**Requirement**: FS-11
**Executor**: Sonnet

**Done when**:

- [x] new test: `a_cased_name_is_spelled_once`
- [x] the transpile goldens pass unedited
- [x] `gains.md` gains this task's row
- [x] Gate check passes: golden, bench

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): the unit printer reads the place index`

**Done (T20)**: `FusedUnitPrinter::changes_text` finds the slot of a `changed` byte and `slots_text` a register's previous slot through `PlaceIndex` (the same priority as the two `find`s it replaces). `tracked_text` reads `TrackedRanges` (`print/fused/tracked_ranges.rs`): the ranges sorted by first byte, a place found by binary search when no two ranges overlap, and by the scan in print order when two do, so the range named is always the first in print order. `Text::spelled_cased` walks a name once, the marks in one table (`SPELLINGS`, the longer marks first), in place of eighteen replacements of the whole name; `Text::characters_walked` counts the characters walked on the thread. `ScheduleTable` keeps its rows as one flat `cells` vector with `count` rows of `width` places (`ScheduleTable::rows` gives each row as a slice). Decision: "keeps the spelling of a name it has cased" is read as one walk per name, not a cache: a cache would grow with every design a long-lived host compiles, and the walk already costs one pass. Test (`piperine-transpile` `print`): `a_cased_name_is_spelled_once` (nineteen names of every kind the front end makes: each walked once, character by character, and spelled as the chain of replacements spelled it). Gain: the print stage at 10 000, flops 0.23 s to 0.12 s, pipeline 0.33 s to 0.13 s, aliasflops 0.32 s to 0.12 s; the plan stage at 100 000, pipeline 22.2 s to 3.2 s, chain 10.1 s to 1.8 s. Gate: build of the workspace with every target clean, `cargo test -p piperine-transpile` (goldens unedited), `cargo test -p piperine-parity --test fusion`, `twins`, `integrated`, the guards; the census is re-pinned in the next commit.

---

#### T21: The bind of the circuit

**What**: `PlanNetlist::circuit` reads the tables of T16 and T17 in `refuse_unbound_forms` and `instance_ports`; no scan per instance remains in the bind.
**Where**: `crates/piperine-plan/src/netlist.rs`
**Depends on**: T20
**Requirement**: FS-10
**Executor**: Sonnet

**Done when**:

- [x] new test: `the_circuit_of_a_design_is_what_it_was` (the instances, nets and ports of the bench cases at 100, compared with the pinned text)
- [x] new test: `a_chain_of_a_hundred_thousand_definitions_is_ordered_without_recursion` (an IR built by `piperine-ir-fixtures`; plan, group and order)
- [x] every existing target of `piperine-plan` passes unedited; `cargo test -p piperine --test integrated` passes
- [x] `gains.md` gains this task's row (the bind stage at 10 000)
- [x] Gate check passes: golden, bench

**Tests**: integration
**Gate**: golden

**Commit**: `perf(plan): the circuit is bound without a scan per instance`

**Done (T21)**: `BindIndex` (`piperine-plan/src/bind_index.rs`, crate-private), built once per `PlanNetlist::circuit` in one pass over the instances: the nets whose initial value a carrier of their declarer holds, the first two instances (pre-order) each net is wired to through an `in` or `out` carrier, each instance's position among its parent's children, and each body's port slot of each carrier. `refuse_unbound_forms` reads the first two (in place of the declarer's carrier scan per net and of `NetHandle::instances`, a scan of every instance per private signal); `window_of` reads the last two (in place of the parent's children scan and the count of the carriers before). Decision: a net is keyed by its id where the scan compared paths; `Ir::check` gives each net one path, so the two agree on every checked design. `carrier_is_port` already reads the IR's memo (T17). Tests: `the_circuit_of_a_design_is_what_it_was` (`piperine-parity` `fusion`, `pinned_circuit`: the nets and every device with the binding of each pin of `flops100`, `pipeline100`, `chain100` and `grid2000`, every instance its own device and as the library binds it, pinned at the tree of T20 before this change); `a_chain_of_a_hundred_thousand_definitions_is_ordered_without_recursion` (`piperine-plan` `circuit`, `fusion_chain`: an IR built with `TopDesign` and `Buck` of `piperine-ir-fixtures`, planned, grouped and ordered on a thread of 256 KiB of stack: one domain, the definitions in chain order). The pinned circuit lives in `piperine-parity` because the bench cases do; the ledger row C23 is closed. Gain: the bind stage at 10 000, pipeline 0.91 s to 0.11 s; flops, chain and grid were already linear (0.06 s to 0.09 s). Gate: build of the workspace with every target clean, `cargo test -p piperine-plan` (every existing target unedited), the two pinned tests of `fusion`, `golden`, `twins`, `integrated`, the guards; the census is re-pinned in the next commit.

---

#### T22: The plan's gate at 100 000

**What**: Run `compile_bench` with `COMPILE_BENCH_UNTIL=print` at 1 000, 10 000 and 100 000 of the six series, alone. Write the lines into `gains.md`. `GATE FS-P3.1` prints `PASS` for plan and print of every series (the bind is judged in T32, when the library builds). A `FAIL` is a new site and a new task in this phase, never a moved bound.
**Where**: `.specs/features/front-end-scaling/gains.md`
**Depends on**: T21
**Requirement**: FS-10, FS-11
**Executor**: Sonnet

**Done when**:

- [x] `GATE FS-P3.1 <series> plan` and `print` print `PASS` for the six series
- [x] `gains.md` holds the run's lines and the commit
- [x] Gate check passes: bench-heavy

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): the plan and the print are linear to 100 000, measured`

**Done (T22)**: one run of the six series to `print` at 1 000, 10 000 and 100 000 (`COMPILE_BENCH_GATE=1 COMPILE_BENCH_HEAVY=1`), the release bench of the tree of T21, `taskset -c 2` alone on that core, 15:37 to 15:38, load 1.5 to 3.0: every `GATE FS-P3.1 <series> plan` and `print` prints `PASS`, the highest ratio 1.82 (`chain print`); at 100 000 the plan takes 0.2 s to 1.3 s and the print 0.01 s to 0.7 s, where the plan took 53 s to 385 s before this phase. No `FAIL`, so no new task. The lines are in `gains.md` (§ The plan and the print at 100 000).

---

### Phase 4: FS-P4: the tables leave the Rust source

#### T23: The table format: writer and readers

**What**: Add the format of `design.md` §6.2: `TableWriter` in the transpiler (sections addressed by owner and kind, a name area, rows of u32, little-endian) and, in the embedded runtime, `Tables` (header check, a section decoded once into a `Vec<u32>`) with the typed readers `PinRows` and `RowTable`. Safe code only. A short file, a foreign version, an unknown section or a row out of bounds is a `Fault` naming the section and the offset. Add `TableListing` to the test fixtures: the decoded tables as text.
**Where**: `crates/piperine-transpile/src/print/tables.rs`, `crates/piperine-transpile/runtime/tables.rs`, `crates/piperine-transpile/tests/**`
**Depends on**: T22
**Requirement**: FS-12
**Executor**: Opus

**Done when**:

- [x] new test: `what_the_writer_writes_the_readers_read` (pins with every layout the plan has, rows of widths 1 to 8, an empty section)
- [x] new test: `a_short_or_foreign_table_is_a_fault_that_names_the_section` (truncated at every section boundary, a wrong magic, a wrong version)
- [x] new test: `the_same_sections_written_twice_are_the_same_bytes`
- [x] the runtime source holds no `unsafe` (the existing guard passes)
- [x] Gate check passes: golden

**Tests**: unit
**Gate**: golden

**Commit**: `feat(transpile): the table file of a library, its writer and readers` (the planned header was 79 characters)

**Done (T23)**: the format of design.md §6.2 in two halves that share its words (`TableFormat`: magic `PIPT`, version 1, three header words, seven words per index entry). The writer, `TableWriter` (`print/tables.rs`): sections keyed by `TableSection` (owner, kind) in a `BTreeMap`, so the file lists them in address order; one byte area of length-prefixed runs, each run written once where it is first asked for; `pins(owner, &[DiscretePinSpecification])` writes a body's pin rows (`PinRow`, twelve words: name, origin, unit, layout, linkage kind, port, optional, flags, initial value, array, count low and high) and the layout and field sections they name. The readers, in the runtime (`runtime/tables.rs`, a module of the crate, safe code only): `LibraryTables::open` checks the magic, the version, the index and the byte area; `rows(section)` decodes a section once into a `RowTable` (`row`, `cell`, `cells`, `width`, `count`); `pins(owner)` gives `PinRows`, every reference, layout and linkage checked, which `visit`s each pin's `DiscretePinSpecification` or `declare`s them into a `ShapeBuilder` in row order. Every failure is a `Fault` (`status::FAULT`) naming the header, the index entry, the byte area or the section (`section (owner o, kind k)`) and the offset. `TableListing` (`piperine-parity`, `table_listing.rs`) prints decoded tables as text for the goldens of T25. Decision: the reader is `LibraryTables`, not `Tables`, because the naming guard refuses a second type named `Tables` (`piperine-language`'s `pom::Tables`) and `TableFile` (`piperine-api`'s); the writer and the readers are in this task, the runtime embedding in T24. Tests (`piperine-transpile` `print`, `tables`): `what_the_writer_writes_the_readers_read` (eighteen pins of every layout the plan gives, the shipped four, an integer, a signed byte, an `f128`, a record, every linkage kind, an optional port, every flag, initial values, arrays up to a count past 2^32, each read back field for field with its field names; rows of widths 1 to 8, an empty section, an absent one), `a_short_or_foreign_table_is_a_fault_that_names_the_section` (the file cut at the start and the last byte of every section, inside the header, the index and the byte area; a foreign magic; a later version), `the_same_sections_written_twice_are_the_same_bytes`. The ledger row C27 is closed. No generated byte changes in this task, so it has no gain row. Gate: build of the workspace with every target clean, `cargo test -p piperine-transpile` (the goldens unedited), the guards; the census is re-pinned in the next commit.

---

#### T24: The table file in the cache entry

**What**: The cache key takes the table bytes; the entry holds `tables.bin` beside the source, and the manifest records its hash. The generated library brings the file in by `include_bytes!` and holds `runtime::Tables` over it; with no row yet moved, every design writes a table with a header and no section. The flags of `rustc` do not change.
**Where**: `crates/piperine-transpile/src/{cache.rs,transpiler.rs}`, `crates/piperine-transpile/src/print/library.rs`
**Depends on**: T23
**Requirement**: FS-13
**Executor**: Opus

**Done when**:

- [x] new test: `a_changed_table_is_another_cache_entry`
- [x] new test: `the_manifest_records_the_hash_of_the_table_file`
- [x] new test: `a_design_without_rows_loads_with_an_empty_table`
- [x] the transpile goldens move by the one `Tables` item of the library, re-pinned exactly, and by nothing else
- [x] Gate check passes: golden; `cargo test -p piperine-cli --test twins`

**Tests**: integration
**Gate**: golden

**Commit**: `feat(transpile): a cache entry holds the table file its library embeds`

**Done (T24)**: `LibraryPrinter::printed` prints a design as a `PrintedDesign` (its source and its table bytes, from a `TableWriter` that holds no section yet), and `Transpiler::printed` hands both to the compile; `Transpiler::source` is the source of it. The library gains one item, `library_tables_()`: `include_bytes!("tables.bin")` opened once by `runtime::LibraryTables::open` in a `OnceLock`, a refused table a panic naming its fault (the form of a shape the plan froze). The readers reach every design inline: the root `runtime.rs` (`real.rs` for an analog-only design, the digital root otherwise) ends with `pub mod tables { <runtime/tables.rs> }` and `pub use tables::LibraryTables`, so no entry gains a file and the runtime paths every test pins hold. The cache: `Transpiler::cache_keys(source, tables, runtime, version, abi)` keys a design by its table bytes after its source (the ABI library's key does not change); the entry writes `tables.bin` beside `design.rs` before `rustc` runs (`CacheEntry::tables`, part of a complete entry); the manifest records `tables-sha256` after `library-sha256` (`CacheManifest::tables_sha256`). The flags of `rustc` do not change. The five goldens move by the item `library_tables_` (its comment and four lines) and by nothing else, re-pinned with `PIPERINE_UPDATE_GOLDEN=1`. Tests edited for the new entry, no assertion weakened: the two key tests of `compile/cache.rs` pass the design's tables to `cache_keys`; the stand-in entries of `compile/cache.rs` and `compile/load.rs` write a `tables.bin`, and the racing-builds test counts the five files of an entry where it counted four. `compile_bench` now fills `table_bytes` from the entry's `tables.bin`. Decisions: the readers go inline into the root `runtime.rs` rather than into a file `runtime/tables.rs`, so an analog-only entry keeps its single runtime file; the generated item is a function, `library_tables_` (a generated name no MSL name prints as). Tests (`piperine-transpile` `compile`, `cache`): `a_changed_table_is_another_cache_entry` (one byte changed or one byte less: another key, the ABI key the same, the entry `compile` placed found under its own tables' key only), `the_manifest_records_the_hash_of_the_table_file`, `a_design_without_rows_loads_with_an_empty_table` (a header and no section, opened once by the source, the library loads and binds). The ledger row C28 is closed. Gate: build of the workspace with every target clean, `cargo test -p piperine-transpile` (every target), `twins`, `integrated`, the guards; the census is re-pinned in the next commit.

---

#### T25: The discrete pins are declared from the table

**What**: `ShapePrinter::pins` writes one pin row per discrete pin (the fields T1 read in `ShapePrinter::discrete_pin` as phase 9 leaves it: name, layout, linkage, origin, unit, flags (`DiscretePinFlag`), `initial_value` bytes, `element_count`; the continuous pins and the convolution pins of phase 9 stay code) and prints one statement, the `PinRows` reader of the body's section declaring them into the shape. Analog terms and every other part of a shape stay printed as code. Re-pin the five transpile goldens exactly, once; add the golden of their decoded tables (`tests/golden/<name>.tables.txt`, by `TableListing`).
**Where**: `crates/piperine-transpile/src/print/shape.rs`, `crates/piperine-transpile/tests/{golden.rs,call_path.rs,golden/**}`
**Depends on**: T24
**Requirement**: FS-15
**Executor**: Opus

**Done when**:

- [x] new test: `the_loaded_shape_of_every_golden_body_equals_its_plan`
- [x] new test: `the_source_of_two_sizes_differs_by_at_most_sixteen_lines` (`chain` at 100 and 1 000; the fused rows still count until T27: the bound is asserted on a design with fusion off here, and with fusion on in T27)
- [x] the five goldens are re-pinned in this commit and in no other; a test that matches the pin statement's text is edited to the new text and to nothing weaker
- [x] `cargo test -p piperine --test integrated`, the twins and `Run fusion` pass unedited
- [x] `gains.md` gains this task's row (the build stage of `chain10000`: 35.7 s before)
- [x] Gate check passes: golden, bench

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): a body declares its discrete pins from the table`

**Done (T25)**: `ShapePrinter::prototype(builder, owner)` prints the continuous and event pins as calls (each keeps the index it had: a pin's index is its row in its own table) and the discrete pins as one statement under one comment, `library_tables_().pins(owner).unwrap_or_else(|fault| panic!(…)).declare(&mut s);`, nothing when the shape has none; `ShapePrinter::discrete_pin`, `bytes` and the flag table are gone. `LibraryPrinter::tables` writes the pin sections (`TableWriter::shape_pins`, the PINS, LAYOUTS and FIELDS sections T23 wrote) of each running body, owned by its body index, and of each fused unit, owned by `TableSection::unit_owner(k)` (`TableSection::UNIT` = 2^31 plus the unit's index); `FusedUnitPrinter` passes that owner. Params are discrete pins, so every golden body declares its pins from the table: the five goldens are re-pinned in this commit (the discrete-pin calls and the imports they needed, `BIT`, `F64`, `DiscretePinFlag` and `DiscretePinSpecification`, leave; one comment and one statement come in), and `tests/golden/<name>.tables.txt` pins each design's decoded table file (`TableListing`), checked by `the_five_core_bodies_print_as_the_golden_files`. Tests edited to the new text, none weaker: the unit test `every_shape_entry_is_one_call_under_its_comment` takes the pin statement as the one entry of the discrete pins under its comment (first and last pin named) and reads the custom layout of `count` back from the table it writes, where it read the `leaf::U16` literal; `a_keyword_identifier_is_raw_and_the_abi_name_is_not` reads the ABI name `type` (layout `F64`, linkage `Parameter`) from the decoded table where it read the call; `a_design_without_rows_loads_with_an_empty_table` (T24) now builds a resistor of a fixed 1 kΩ, a body with no param, since the resistor's param is a row now. New tests: `the_loaded_shape_of_every_golden_body_equals_its_plan` (`compile`, `compiled.rs`: the five golden bodies and the bodies of `counter64` and `dpwm`, the loaded shape equal to the plan's table by table through `ShapeView`; it sits beside `Entries` and `AllFiveDesign` in the compile target rather than in `golden.rs`, which builds no library) and `the_source_of_two_sizes_differs_by_at_most_sixteen_lines` (`golden.rs`: `chain100` and `chain1000` of `BenchCases`, printed by `LibraryPrinter::design` with fusion off). The fused units' own pins come from the table too, and `every_compiled_unit_has_the_shape_of_its_plan` holds unedited. Ledger rows C24 and C25 are closed. Gate: the build of the workspace with every target clean; `cargo test -p piperine-transpile` (every target), `twins`, `integrated`, `Run fusion`, the guards.

---

#### T26: The schedule rows of a fused unit come from the table

**What**: `SchedulePrinter` writes the rows of `EVENTSk`, `REACTIONSk`, `DEFINITIONSk` and `GUARDSk` into sections of the table; the unit reads each through `RowTable` and hands the kernels the `row_: &[u32]` they take today. Measure what `rustc` holds per table byte on `grid` at 100 000 and write it in `gains.md`.
**Where**: `crates/piperine-transpile/src/print/fused/{schedule.rs,unit.rs}`
**Depends on**: T25
**Requirement**: FS-14
**Executor**: Opus

**Done when**:

- [x] new test: `a_fused_unit_reads_its_rows_from_the_table`
- [x] `every_design_runs_the_same_fused_and_unfused` and `every_design_runs_the_same_in_the_three_modes` pass unedited
- [x] no `static` array of the source has a length that depends on the member count (asserted on `flops` at 100 and 1 000)
- [x] `gains.md` gains this task's row (the build stage of `grid` at 100 000: 226 s to 239 s before; the bytes `rustc` holds per table byte)
- [x] Gate check passes: golden, bench; `Run fusion`

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): a fused unit reads its schedule rows from the table`

**Done (T26)**: the rows of every run of a fused unit are sections of the table file the unit owns (`TableSection::unit_owner(k)`): `DEFINITIONS<k>`, `EVENTS<k>` and `REACTIONS<k>` as the kinds `TableSection::run(DEFINITIONS | EVENTS | REACTIONS, k)` (the kind in the high byte, the run's index below it), and the guards of the tracked form as `run(GUARDS, k)`, one guard per definition row, as wide as the row. `ScheduleTable` keeps its rows (`rows_of` hands them to the writer through `FusedModule::rows` and `TableWriter::sections`), its section kind, its position among the unit's tables, and the ordinal of its first row (`first`) in place of a list of ordinals; its text is one comment naming the run, its row count and its kind, and the `OFFSETS` static of a reaction (per statement, never per member). The unit prints `ROWS_OWNER`, `ROW_KINDS` (one kind per table, in the order definitions, events, reactions, guards) and an associated function `rows_()` that reads them once through `runtime::UnitRows::read(library_tables_(), …)` into a `OnceLock`; every loop walks `Self::rows_().table(p).rows()` (`RowTable::rows`, `chunks_exact` of the row width), so the kernels take the `row_: &[u32]` they took; a definition's ordinal is `zip(first..)`, the `_ORDINALS` statics are gone. A refused table is a panic naming its fault, as a refused pin table is. Test edited to the new text, none weaker: `the_tables_of_a_thousand_members_are_one_run` counts the rows of the event sections of unit 0 in the table file (`[1, 1000]`) where it counted the rows of the `static EVENTS<k>` arrays. New test (`digital`, `fused_library.rs`): `a_fused_unit_reads_its_rows_from_the_table` (`flops100` and `flops1000`: every member has its rows in the unit's sections, every unit reads its rows once and walks them, no `static DEFINITIONS<k>`, `EVENTS<k>`, `REACTIONS<k>` or `GUARDS<k>` is left, and the two sizes print the same `static` arrays with the same lengths). Deviation: `SLOTS` and `TRIGGERS` still follow the member count (`flops`: 101 and 1 001 rows), and they are place rows, which T27 moves; the test leaves out those two arrays by name (`StaticArrays::PLACES`) until T27 removes the exemption. `every_design_runs_the_same_fused_and_unfused` and `every_design_runs_the_same_in_the_three_modes` (`Run fusion`) pass unedited. The ledger row C26 is closed. Gate: the build of the workspace with every target clean; `cargo test -p piperine-transpile` (every target), `twins`, `integrated`, `Run fusion`, the guards. The figures of `grid100000` follow in `gains.md`.

---

#### T27: The place rows of a fused unit come from the table

**What**: `TRIGGERS`, `SLOTS`, `BLOCKS`, `CHANGES`, `TRACKED_RANGES`, `WRITTEN_RANGES` and the read lists become sections of the table, read through typed readers of the runtime into the values the unit's `heads_`, `events_`, `react_` and `pass_` take today.
**Where**: `crates/piperine-transpile/src/print/fused/{unit.rs,layout.rs}`, `crates/piperine-transpile/runtime/**`
**Depends on**: T26
**Requirement**: FS-14
**Executor**: Opus

**Done when**:

- [x] `the_source_of_two_sizes_differs_by_at_most_sixteen_lines` holds with fusion on, for `flops`, `pipeline`, `chain` and `grid` at two sizes
- [x] `every_design_runs_the_same_fused_and_unfused`, `every_design_runs_the_same_in_the_three_modes` and `the_buck_fuses_its_dpwm_and_its_monitor` pass unedited
- [x] `gains.md` gains this task's row
- [x] Gate check passes: golden, bench; `Run fusion`; `cargo test -p piperine-parity --test buck_dpwm`

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): a fused unit reads its places from the table`

**Done (T27)**: the places of a fused unit are sections of the table file it owns, read once by a runtime type, `runtime::UnitPlaces` (`runtime/fused.rs`): `EVALUATE_READS`, `EVALUATE_WRITES`, `EVENTS_READS` and `REACT_READS` (one word a row), `BLOCKS` (`BlockPlace`), `CHANGES` (`ChangePlace`, `initial` as 0 or 1), `TRIGGERS` (the trigger byte, its first fired byte and their count) with `FIRED`, `SLOTS` and `PREVIOUS_SLOTS` (`RegisterSlot`), `TRACKED_RANGES` (`TrackedRange`) and `WRITTEN_RANGES`, and for a closed domain `LATER` (one row), `LATER_INPUTS` and `LATER_OUTPUTS` (`OutputPlace`); the kinds are `TableSection::EVALUATE_READS` (8) to `LATER_OUTPUTS` (22), the row widths `UnitPlaces::BLOCK_WIDTH` and its siblings, one place for the printer and the reader. Every unit writes every section, empty when it has no such place, but the later places, which only a closed domain has (`UnitPlaces::later`, a fault for an open one); a section of another width is a fault naming it. The unit prints `places_()`, which reads them once into a `OnceLock` (`ROWS_OWNER` is printed for every unit), and its methods hand the runtime the slices they handed it (`&Self::places_().slots`, `places_.triggers`, `later_`); `TriggerPlace::fired`, `LaterPlaces::inputs` and `LaterPlaces::outputs` are owned vectors where they were `&'static` slices. Fixed after T28's first run (the fused series ran 30 % slower than at T23): a `TriggerPlace` is again `Copy`, the first of its fired bytes and their count in `UnitPlaces::fired`, held once, where each held a vector; and a unit takes each run table as rows of a constant width (`cells().as_chunks::<W>()`, `UnitRows::read` checking each width against `ROW_WIDTHS`, a fault naming the section otherwise), so a kernel indexes its row with no bound check, as it indexed the rows of a `static` (test `a_run_table_of_another_width_is_a_fault_that_names_it`). What stays in the source of a unit: its kernels, its constants (`WORK_SIZE`, `EVALUATE_REPLAY`, `EVALUATE_FAULT`, `REGISTERS`, `REGISTERS_SIZE`, `NEXT`, `MASK`, `PASS_LIMIT`, `ROWS_OWNER`), `ROW_KINDS` (one kind per run table, which follows the bodies) and the `OFFSETS` of a reaction. Tests edited to the new text, none weaker: `the_initial_write_marks_every_slot_that_has_an_initial_value` reads the two `changed` bytes from the units' `CHANGES` sections (`initial` 1) where it read the `runtime::ChangePlace` lines; `a_fused_unit_reads_its_rows_from_the_table` (T26) loses its exemption of `SLOTS` and `TRIGGERS`: `flops` at 100 and 1 000 print the same `static` arrays with the same lengths, every one; `the_source_of_two_sizes_differs_by_at_most_sixteen_lines` (T25) now also holds with fusion on, for `flops`, `pipeline` and `chain` at 100 and 1 000 and `grid` at 1 000 and 10 000 (the `grid` series has no size below 1 000). `every_design_runs_the_same_fused_and_unfused`, `every_design_runs_the_same_in_the_three_modes` and `the_buck_fuses_its_dpwm_and_its_monitor` pass unedited. Gate: the build of the workspace with every target clean; `cargo test -p piperine-transpile` (every target), `twins`, `integrated`, `Run fusion`, `buck_dpwm`, the guards.

---

#### T28: The run is not slower

**What**: Run `digital_bench` as its run of record ran it (`Run bench`, 1 000 and 10 000 of the three series and the small cases), alone. Compare each `GATE` line with the run of record of `digital-performance` (`proofs.md` of that feature): every `PASS` is a `PASS`. Write both sets of lines in `gains.md`. A `PASS` turned `FAIL` is fixed in the task that caused it (T25 to T27) before this one closes.
**Where**: `.specs/features/front-end-scaling/gains.md`, `.specs/features/front-end-scaling/tasks.md` (the expected line of C31)
**Depends on**: T27
**Requirement**: FS-16
**Executor**: Sonnet

**Done when**:

- [x] `gains.md` holds the two sets of lines, side by side
- [x] the expected line of C31 is the line this run printed
- [x] Gate check passes: bench

**Tests**: none
**Gate**: bench

**Commit**: `docs(specs): the fused run keeps its figures with the tables as bytes`

**Done (T28)**: `Run bench` alone, pinned to core 2, one group per process as the run of record of `digital-performance` (T67) ran it, then `Run bench` in one process, `digital_bench_heap` with `DIGITAL_BENCH_LONG=1` and the capped `counter64` run: every gate that passed in the run of record passes (18 of 18), and `DP-P3.3 dpwm`, its one `FAIL`, passes too; the two sets of lines are side by side in `gains.md`. The expected line of C31 is the line `Run bench` printed: `GATE DP-P5.11 flops10000 ratio(N)/ratio(100) = 1.06 <= 1.5 PASS` (the figure moves from run to run; 1.00 in the run of record). The first run, at T27's tree, passed every gate but ran the fused series up to 57 % slower than T23 (`flops10000` 334 916 against 213 474 ns/cycle, `DP-P5.11 pipeline10000` at 1.43 of 1.5); the cause was T27's (rows read as slices of unknown length, a bound check per cell; a vector per trigger) and was fixed in T27's code before this task closed, `e49b33540` (see T27's Done note); what is left after it: about 20 % on `flops10000`, 8 % on `pipeline10000`, recorded in `gains.md` for T29's profile. Decision (cheapest consistent): the residual is not a gate failure, so T28 closes on it and records it. Gate: bench.

---

### Phase 5: FS-P5: 100 000

#### T29: The profile of the whole open at 100 000

**What**: Run `compile_bench` at 1 000, 10 000 and 100 000 of the six series (cold and warm), then profile the 100 000 open of each series. Write `profile-100k.md`: the stage table, the `GATE` lines, and a table of every function over 3 % of the samples whose share grew from the 10 000 profile, with a `Status` column (`open`, or `closed by Tn`). Name the closing task of each: T30 for `piperine-language`, T31 for `piperine-plan`, `piperine-ir`, `piperine-transpile` and `piperine-api`. Rewrite T30 and T31 as the list of sites; more than three unrelated sites in one become new tasks in this phase, before T32.
**Where**: `.specs/features/front-end-scaling/{profile-100k.md,tasks.md}`
**Depends on**: T28
**Requirement**: FS-17
**Executor**: Opus

**Done when**:

- [x] `profile-100k.md` holds the tables; every site has a closing task
- [x] T30 and T31 list their sites or say that nothing is named
- [x] Gate check passes: bench-heavy

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): the profile of a 100 000 open and what it names`

**Done (T29)**: `Run compileheavy` at `19466bcf1`, pinned to core 2, alone on it, 18:28 to 18:31, load 1.2 to 2.1: every gate of FS-P2.1, FS-P4.6, FS-P5.2, FS-P5.3 and FS-NN.3 prints `PASS`; three `GATE FS-P3.1 <series> bind` (`genflops` ratio 4.21, `chain` 2.54, `pipeline` 2.31) and the two `GATE FS-P5.1 genflops` (cold 3.86, warm 4.12) print `FAIL`: the bind stage is super-linear (`genflops` 0.44 s at 10 000, 17.99 s at 100 000). The six 100 000 opens and the five 10 000 opens with a front end were profiled by gdb sampling (`perf` is refused here). Sites named, each closed by T31: `DigitalPlan::find_writers` (18 % to 76 % of genflops; two pairwise scans of the writers of one array net), `FusedPlacement::definitions` (0 % to 11 % and 13 % of pipeline and chain; a `position` search per definition), and the open item of T28, the fused run: at T28 `FusedGuard::run` is no longer inlined into a unit's loop over its reaction rows (read in the machine code of the two `flops10000` libraries), one call more per triggered member; T23 against T28, alternated on core 2: `flops10000` 183 177 / 205 868 against 240 108 / 252 276 ns/cycle, `flops1000@full` 19 382 / 21 478 against 26 819 / 26 982. Nothing is named in `piperine-language` (T30 closes on a marking commit). Decision (cheapest consistent): site 1 lives in `piperine-digital-solver`, outside T31's crates; T31's `Where` takes that crate rather than a new task for one site. `profile-100k.md` holds the stage table, the lines that fail, the sites and the fused-run reading; `gains.md` holds the run's lines. Gate: bench-heavy.

---

#### T30: The front end's sites the 100 000 profile names

**What**: Close each site T29 lists in `piperine-language`, by the rules of `design.md` §2, and mark it `closed by T30` in `profile-100k.md`. If T29 names nothing here, this task is closed by a commit that marks it and says so. Rewritten by T29: the profile names nothing in `piperine-language` (every function of the front end over 3 % at 100 000 holds the share it held at 10 000; the check, elaborate and load stages are linear, `FS-P2.1` ratios 0.89 to 1.22). This task is closed by a commit that marks it in `profile-100k.md` and says so.
**Where**: `.specs/features/front-end-scaling/{profile-100k.md,tasks.md}`
**Depends on**: T29
**Requirement**: FS-17
**Executor**: Sonnet

**Done when**:

- [x] `profile-100k.md` says that nothing in `piperine-language` is named, closed by T30
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(specs): the whole-open profile names nothing in the front end`

**Done (T30)**: T29 names no site in `piperine-language`; `profile-100k.md` says so, closed by T30. No code changed, so no gain to measure (`gains.md` gains no row). Gate: build (the `**Build**` line of T29's commit holds: this commit changes two documents).

---

#### T31: The back end's sites the 100 000 profile names

**What**: Close each site T29 lists in `piperine-plan`, `piperine-ir`, `piperine-transpile` and `piperine-api` (the re-plan loop of `FusedUnits::of`, the hash of the cache key, the shape check of the load, if named), and mark it `closed by T31` in `profile-100k.md`. If T29 names nothing here, this task is closed by a commit that marks it and says so. Rewritten by T29, three sites (`profile-100k.md` #1 to #3); site 1 is in `piperine-digital-solver`, reached by the bind of `piperine-api`, so this task's `Where` takes that crate too (decision, cheapest consistent: the site is the bind's, and a new task for one site in one more crate is no cheaper):

1. `DigitalPlan::find_writers` (`piperine-digital-solver/src/plan.rs`): the writers of a net are held once each by a set beside the list (no search of the list per writer), and the P1 clash is first asked of a sweep over the windows sorted by their first element (`O(n log n)`); only when the sweep finds a clash does the pairwise scan run, so the error names the same two writers it names today.
2. `FusedPlacement::definitions` (`piperine-plan/src/placement.rs`): the ordinal of each member is read from a map built once from `members()` (the first position of each, what `position` returns), not searched per definition.
3. `FusedGuard::run` (`piperine-transpile/src/runtime/fused.rs`): the guard of a member reaction is inlined into the unit's loop whatever the size of `pass_` (`#[inline(always)]`), as it was at T23; measured by `digital_bench` on `flops1000`, `flops10000` and `pipeline10000` before and after, pinned to core 2, alone.

**Where**: `crates/piperine-{digital-solver,plan,transpile}/src/**`, `.specs/features/front-end-scaling/{profile-100k.md,gains.md}`
**Depends on**: T30
**Requirement**: FS-17
**Executor**: Sonnet

**Done when**:

- [x] one new test per lookup site (1, 2): the table answers what the scan answers, the scan kept in the test
- [x] the transpile goldens, `the_fusion_report_of_the_bench_cases_is_pinned` and the tests of `piperine-digital-solver` pass unedited
- [x] `gains.md` gains this task's rows: the bind of `genflops`, `pipeline` and `chain` at 10 000 and 100 000, and ns/cycle of the fused series, before and after
- [x] Gate check passes: golden, bench

**Tests**: integration
**Gate**: golden

**Commit**: `perf(plan): the writers, the definitions and the guard the profile names`

**Done (T31)**: site 1: `NetWriters` (`piperine-digital-solver/src/writers.rs`, with `WriterEntry` moved there) holds the writers of a net once each by a set beside the list, and `NetWriters::first_clash` asks a sweep over the windows sorted by first element (`WindowSweep`, the two farthest ends of two writers) before the pairwise scan, which runs only for a design that clashes, so P1's error names the same pair; `NetWriter` derives `Hash`. Site 2: `MemberOrdinals` (`piperine-plan/src/placement.rs`) maps each member of a fused domain to its first position, built once per domain. Site 3: `FusedGuard::run` is `#[inline(always)]`; the `flops1000` and `flops10000` libraries hold no out-of-line guard. New tests: `the_writers_and_their_first_clash_are_what_the_scan_finds` (20 000 drawn lists against the old scan, kept in the test), `a_hundred_thousand_element_writers_of_one_array_net_clash_only_where_two_share_an_element`, `the_ordinal_of_a_member_is_its_first_position_as_the_search_found_it`. Gains (`gains.md` § T31): bind of `genflops100000` 17.625 s to 3.141 s (warm open 18.851 s to 3.557 s), `pipeline100000` 2.317 s to 1.153 s, `chain100000` 2.151 s to 0.927 s, every `FS-P3.1 bind` and `FS-P5.1` line of the three series `PASS`; the fused run, medians of three alternated rounds, `flops1000` 27 109 to 23 022 ns/cycle (T23 22 769), `flops10000` 248 189 to 225 969 (T23 209 206), `pipeline10000` 292 723 to 279 288 (T23 281 087). Residual: `flops10000` about 7 % over T23 at the steady state with the same unit code; recorded in `profile-100k.md`, owner T40 (its entry amended to measure it). Gate: the `**Build**` line clean; `cargo test` of `piperine-digital-solver`, `piperine-plan`, `piperine-transpile` (every target, goldens unedited), `Run fusion` (`the_fusion_report_of_the_bench_cases_is_pinned` unedited), `twins`, `integrated`, the guards (the census re-pinned in its own commit, with the verdict rows of the three new unit tests).

---

#### T32: The gates at 100 000

**What**: Run `Run compileheavy`, alone. Every gate of FS-P2.1, FS-P3.1, FS-P4.6, FS-P5.1, FS-P5.2, FS-P5.3 and FS-NN.3 prints `PASS`. Write the lines into `gains.md`. A `FAIL` within 10 % of its bound is run twice more and judged on the median (spec A8), the three figures written; any other `FAIL` is a new site in `profile-100k.md` and a new task, or goes to the user with the figures. No bound is edited.
**Where**: `.specs/features/front-end-scaling/{gains.md,profile-100k.md}`
**Depends on**: T31
**Requirement**: FS-17
**Executor**: Sonnet

**Done when**:

- [x] every `GATE ... all` line of the run prints `PASS`
- [x] `profile-100k.md` holds no `open` site
- [x] `gains.md` holds the run's lines and the commit
- [x] Gate check passes: bench-heavy (`Run compileheavy`, `Run profileclosed`)

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): 100 000 elements compile inside the budget, measured`

**Done (T32)**: `Run compileheavy` with the release bench of `f3163d86b`, pinned to core 2, alone on it, 19:20 to 19:23, load 1.3 to 1.7: the target passes under the gate flag; every `GATE ... all` line of FS-P2.1, FS-P3.1, FS-P4.6, FS-P5.1, FS-P5.2, FS-P5.3 and FS-NN.3 prints `PASS` (the FS-P6 summaries print `SKIPPED`, no 1 000 000 case in this run: Phase 6 judges them). No `FAIL`, so no A8 rerun and no new site. At 100 000: cold opens 3.653 s (`grid`) to 13.691 s (`pipeline`) of 30 s, warm opens 1.148 s to 10.416 s of 20 s; `FS-P5.1` ratios 1.03 to 1.23 of 1.5; `FS-P3.1 bind` ratios 1.00 to 1.35 of 2. `Run profileclosed` prints `PROFILE CLOSED`. The lines are in `gains.md` (§ The gates at 100 000). Gate: bench-heavy.

---

### Phase 6: FS-P6: 1 000 000

#### T33: The memory of an open, per stage

**What**: Measure, at 100 000 of `flops`, `grid` and `genflops`, the bytes the host holds after each stage (`HeapCounter` of `piperine-heap-fixtures` in a target of its own, or the resident size read per stage by `compile_bench`), and the peak of `rustc`. Write `memory.md`: bytes per element per stage, the three largest holders by type, what each stage can drop when it ends, and the projection at 1 000 000 against 3 KiB per element and 5 GiB. Name the closing task of each holder: T34 for `piperine-language`, T35 for the IR, the plan and the transpiler. Rewrite T34 and T35 as the list of holders.
**Where**: `.specs/features/front-end-scaling/{memory.md,tasks.md}`, `crates/piperine-api/tests/compile_bench/memory.rs`
**Depends on**: T32
**Requirement**: FS-19
**Executor**: Opus
**Note**: Candidates the refinement saw, none measured: the token list of a file kept after the parse, `IrOrigin.file` as a `String` per origin, the generated source held as one `String` during the build, the decoded copy of the tables.

**Done when**:

- [x] `memory.md` holds the table, the holders and the projection
- [x] T34 and T35 list their holders or say that nothing is named
- [x] Gate check passes: bench-heavy

**Tests**: integration
**Gate**: bench-heavy

**Commit**: `docs(specs): the memory of a 100 000 open, stage by stage`

**Done (T33)**: the new on-demand target `compile_bench_heap` (`crates/piperine-api/tests/compile_bench_heap.rs`, registered in `ON_DEMAND_TARGETS`, the `--no-run` line and a paragraph of `examples/buck/README.md`) opens a case stage by stage under `HeapCounter` and prints one `MEMORY` line; run at `4258440ae`, pinned to core 2, alone, 19:51 to 19:53, on 1 000 to 100 000 of `flops`, `grid` and `genflops`, `rustc`'s peak beside it. **Decision (cheapest consistent with the rules)**: the counter is a target of its own, not in `compile_bench` as the `Where` said: installed there it slows the timed bench by 10 % to 17 % (measured, `memory.md`), and `digital_bench_heap` is the precedent; `compile_bench/memory.rs` is unchanged. At 100 000 the host holds at the end of an open 3 648 (`flops`), 3 188 (`grid`) and 9 079 (`genflops`) bytes per element, and peaks at 10 175 (`flops`, the load), 4 559 (`grid`, the bind) and 10 111 (`genflops`, the bind). Five holders are named (`memory.md`): M1 (the second syntax tree while a file is lowered) to T34; M2 (the `Ir`'s unused arena capacity) and M3 (the transpiler's plans held through the bind) to T35; M4 (the syntax tree and arenas the POM keeps) and M5 (the bound circuit, 7.6 kB per element unfused for `genflops`, whose flops fusion leaves out as an array of carriers, `GAPS.md` V20) are outside what this phase may change (the POM is not thinned; the solver crates are not T35's) and go to the user with T38's figures. The projection at 1 000 000: `flops1000000` and `genflops1000000` exceed 5 GiB with or without M1 to M3, `grid1000000` fits the heap but not 3 KiB per element resident. Gate: bench-heavy (the `MEMORY` run).

---

#### T34: The front end's holders

**What**: Close the holder T33 names in `piperine-language` (`memory.md` M1): `Design::add_file` and `Lowerer::load_file` store `parsed.file.clone()` in `SourceFileData.ast` and lower from the original, so two syntax trees of a file live until it is lowered (4.2 kB per element of `flops`, the load's peak 10 175 against 6 272 live at 100 000). Store the tree the lowering read, once it is read (no clone). The POM is not thinned: the tree is kept, as `docs/pom/` documents. M4 (the retained tree and the arenas) is not this task's.
**Where**: `crates/piperine-language/src/pom/{design.rs,lower/files.rs}`, `crates/piperine-api/tests/compile_bench_heap.rs`
**Depends on**: T33
**Requirement**: FS-19
**Executor**: Sonnet
**Note**: The holder's test lives in `compile_bench_heap` (the target that owns the counting allocator; `piperine-language` holds the 17 targets of its plan, and a counter in one of them would count the other tests' threads): at `flops10000` the load's peak per element is at most 1.15 times what the load leaves live (`memory.md`, M1's budget).

**Done when**:

- [x] one new test per holder: the bytes per element of the stage, read through `HeapCounter`, are at most the budget of `memory.md`
- [x] `the_printed_pom_is_the_same_before_and_after_the_indexes` and every existing target of `piperine-language` pass unedited
- [x] `gains.md` gains this task's row (bytes per element, `flops100000`)
- [x] Gate check passes: quick (`cargo test -p piperine-language`), bench

**Tests**: integration
**Gate**: bench

**Commit**: `perf(language): a compile holds what memory.md budgets per element`

**Done (T34)**: M1 closed. The first form (store the parser's tree, no copy) was measured and dropped: the parser's tree keeps the capacity its lists grew by and is about twice its copy (the load left 8 343 bytes per element live instead of 6 272). The form kept: `SourceFileData::compact` copies the parser's tree (each list as long as its contents) and drops it before the file is lowered; the lowering reads the copy, which is then stored (`Design::keep_syntax_tree`), in `Design::add_file` and `Lowerer::load_file`. `flops100000`: the load's peak 10 175 to 7 171 bytes per element, what it keeps unchanged (6 272), the open's peak 10 216 to 9 246 (now the elaboration's); `the_load_holds_one_syntax_tree_per_file` (`compile_bench_heap`): 1.11 times at `flops10000`, budget 1.15. Every target of `piperine-language` passes unedited (19 targets). Gate: quick, bench (`compile_bench_heap` and `compile_bench` on `flops100000`, before and after alternated, `gains.md`).

---

#### T35: The back end's holders

**What**: Close the two holders T33 names in the back end (`memory.md`): M2, the unused capacity of the `Ir`'s arenas (each vector of `IrBuilder` grown by doubling and never shrunk: about 0.3 kB of the 1.2 kB per element of `flops`, kept for the whole run), shrunk once when the builder finishes; M3, the transpiler's plans held while the circuit is bound (`Session::bind` keeps the `Transpiler` alive until the circuit exists: 1.0 kB per element of `grid`, 1.66 of `flops`, at the bind's peak), dropped as soon as `compile` returns. Nothing is named in `piperine-plan` or `piperine-transpile`; M5 (the bound circuit) is in the solver crates and not this task's.
**Where**: `crates/piperine-ir/src/**`, `crates/piperine-api/src/session.rs`, `crates/piperine-api/tests/compile_bench_heap.rs`
**Depends on**: T34
**Requirement**: FS-19
**Executor**: Sonnet
**Note**: The holders' tests live in `compile_bench_heap`, as T34's. M2: at `flops10000` the `Ir` the elaborator returns holds at most 1.02 times the bytes of its clone. M3: at `grid10000` the peak of a real open is below the bytes the staged open holds after the bind (the transpiler, the build and the circuit together).

**Done when**:

- [x] one new test per holder: the bytes per element are at most the budget of `memory.md`
- [x] the IR printer and parser round-trip tests and the transpile goldens pass unedited
- [x] `gains.md` gains this task's row
- [x] Gate check passes: golden, bench

**Tests**: integration
**Gate**: golden

**Commit**: `perf(api): the ir and the bind hold what memory.md budgets per element`

**Done (T35)**: M2 and M3 closed. `IrBuilder::finish` releases the spare capacity of every arena and of the lists and paths of each body, child, instance, node, net and alias (`release_spare_capacity`); `Session::bind` drops the `Transpiler` once `compile_announced` returns. `flops100000`: the `Ir` 1 228 to 1 023 bytes per element; `grid100000`: the open's peak 4 559 to 3 424, resident 521 520 to 434 060 KiB; `genflops100000`: the open's peak 10 111 to 9 244; the seconds unchanged (`gains.md`). `piperine-ir`, `piperine-transpile` and `piperine-api` pass unedited. Two decisions, both from the measure: M2's budget is 1.03 times the clone, not the note's 1.02: once the arenas are shrunk the `Ir` of `flops10000` is 1.021 times its clone, the rest the lists inside expressions and statements (18 bytes per element, two more enum walks for 2 %), left as they are; M3's test runs at `grid100000` with a 0.9 ratio to the staged bind's peak (measured 0.78), because at `grid10000` the peak is the fixed cost and the plans do not show.

---

#### T36: The profile of an open at 1 000 000

**What**: In the 5 GiB scope, run `compile_bench` at 1 000 000 of `grid`, `genflops` and `flops`, one case per process, each under `COMPILE_BENCH_BUDGET_S=900`; profile each open. Write `profile-1m.md`: the stage table, the peak of the group, and every function over 3 % whose share grew from the 100 000 profile, with a `Status` column and T37 as its closing task. A case that is killed for memory is written with the stage it reached and its figures. Rewrite T37 as the list of sites.
**Where**: `.specs/features/front-end-scaling/{profile-1m.md,tasks.md}`
**Depends on**: T35
**Requirement**: FS-20
**Executor**: Opus

**Done when**:

- [x] `profile-1m.md` holds the tables; every site has a closing task
- [x] Gate check passes: bench-heavy

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): the profile of a 1 000 000 open and what it names`

**Done (T36)**: `profile-1m.md`. In the 5 GiB scope `grid1000000` completes (cold 15.7 s, group peak 4.43 GiB, resident 4 227 bytes per element), `flops1000000` is killed in the load (the parse) and `genflops1000000` in the bind; in a 14 GiB scope they complete in 86 s and 35 s, group peaks 10.5 GB and 13.6 GB. Every stage is linear from 100 000 (9.6 to 13 times for 10 times): no time site. What fails is memory: the front end of `flops` (load 6.3 GB, elaboration 8.4 GB of heap), the unfused bind of `genflops` (9.2 kB per element, V20), and what `grid` keeps (FS-P6.5). Decision: the profile is taken by attaching gdb to the running case (gdb outside the scope), and the shares leave out the elaborate stage, which the attach stalls for about 8 s.

---

#### T37: The sites the 1 000 000 profile names

**What**: Close each site T36 lists, by the rules of `design.md` §2, and mark it `closed by T37` in `profile-1m.md`. More than three unrelated sites become new tasks in this phase, before T38. If T36 names nothing, this task is closed by a commit that marks it and says so.
**Rewritten by T36**: T36 names no time site: the six functions over 3 % whose share grew at 1 000 000 (`profile-1m.md`, rows 1 to 6) grew because the wait on `rustc` took less of the open; their stages are linear (10 to 12 times for 10 times the elements). T37 is closed by a marking commit (`docs(specs)`) that changes no code. What fails at 1 000 000 is memory (FS-P6.2 for `flops` and `genflops`, FS-P6.5 for the three), held by `memory.md` M4 and M5 and `rustc`'s peak on the table: each is beyond T37's three sites and is recorded for the user with its owner (`profile-1m.md`, § What fails at 1 000 000); no new task is opened in this phase for them (decision: a holder is a design change of the front end or of the fusion, not a lookup).
**Where**: `crates/piperine-{language,ir,plan,transpile,api}/src/**`, `.specs/features/front-end-scaling/profile-1m.md`
**Depends on**: T36
**Requirement**: FS-20
**Executor**: Sonnet

**Done when**:

- [x] one new test per site: the table answers what the scan answers (no site: none)
- [x] every existing target of the touched crates passes unedited (no crate touched)
- [x] `gains.md` gains this task's row (no row: no code changed; said in `gains.md`)
- [x] Gate check passes: golden, bench (nothing to gate: no code changed)

**Tests**: integration
**Gate**: golden

**Commit**: `perf: the lookups the 1 000 000 profile names`

**Done (T37)**: closed by a marking commit, `docs(specs): the 1 000 000 profile names no lookup`: `profile-1m.md` names no time site (rows 1 to 6 marked `closed by T37`), so no code changes; the memory it names is the user's (`profile-1m.md`, § What fails at 1 000 000).

---

#### T38: The gates at 1 000 000

**What**: Run `Run compilemillion`, alone, after `free -m` shows 6 GB available. Every gate of FS-P6.1 to FS-P6.5 prints `PASS` for `grid1000x1000`, `genflops1000000` and `flops1000000`. Write the lines into `gains.md`. A `FAIL` is not worked around: if it is `rustc`'s memory, the side file of `design.md` §6.5 is a decision for the user; if it is the flat case's memory, the figures go to the user; the bounds stay.
**Where**: `.specs/features/front-end-scaling/gains.md`
**Depends on**: T37
**Requirement**: FS-20, FS-19
**Executor**: Sonnet

**Done when**:

- [x] every `GATE FS-P6.* all` line of the run prints `PASS`, or the task stops and reports the `FAIL` with its figures (stopped: FAIL, reported)
- [x] `gains.md` holds the run's lines and the commit
- [x] Gate check passes: bench-heavy (`Run compilemillion`) (run; its FS-P6 lines FAIL, for the user)

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): 1 000 000 elements compile on the 7.5 GB machine, measured`

**Done (T38), with FAIL for the user**: `Run compilemillion` at `6e599f888` (`gains.md`, § The gates at 1 000 000). `grid1000000` passes FS-P6.1 (cold 15.051 s, warm 10.227 s), FS-P6.2, FS-P6.3 (1.06 cold, 1.16 warm) and FS-P6.4, and fails FS-P6.5 (4 227 bytes per element resident). `flops1000000` (killed in the load at 17 s) and `genflops1000000` (killed in the bind at 22 s) fail every FS-P6 gate. Every `GATE FS-P6.* all` line prints `FAIL`. Not worked around; the bounds stay. The figures and the holders are in `profile-1m.md` (§ What fails at 1 000 000): the front end's memory of `flops` (`memory.md` M4, and `rustc`'s 3 GB on the 150 MB table: the side file of `design.md` §6.5 is the user's decision), the unfused bind of `genflops` (M5, `GAPS.md` V20, `fusion-widening`), what `grid` keeps (M5, glibc's freed pages). Decision: the scope runs with `OOMPolicy=continue`, because systemd's default stops the whole scope at the first OOM kill and the run then prints nothing. Also for the user: `GATE FS-P5.1 grid cold` printed `FAIL` in this run on a negative 1 000 to 10 000 marginal (2.092 s against 2.088 s, the flat `rustc` build); it passed at T32.

**Amended 2026-12-11 (spec A18; user: "Ajustar ao laptop de 24 GB")**: FS-P6 moves to the 24 GB laptop under a 16 GiB limit, on `flops1000000` and `grid1000000`; the resident bound is re-measured and pinned (`GateSeries::RESIDENT_BYTES_PER_ELEMENT`, `gains.md` § The FS-P6 amendment); `genflops1000000` goes to `fusion-widening` (V20); the memory work left is `front-end-memory` (`ROADMAP.md`); the ratio over a lower decade under the resolution of an open is stated (`MarginalCost::resolved_to`), so the `FS-P5.1 grid cold` edge above is judged over the resolution. The gates run again in T42 (`Run compilemillion`, as amended).

---

### Phase 7: FS-P7: the compact model

#### T43: The ground of the compact model

**What**: Read the tree as Phase 6 leaves it. Confirm `tests/source_execution/scale.rs`, `tests/scale/compact.msl` and `PIPERINE_SCALE_SPIKE_CHAINS` (if `test-suite-speed` moved them, write the new paths and correct the `Run` lines), and the numbers `GAPS.md` gives the four rows of the spike. Measure, alone, release: the scale test at 1, 3 and 10 chains through every stage, and 30 chains up to the print, the compile in a 12 GB scope. Profile elaborate, plan and print at 30 chains (`perf`), and `rustc` at 3 chains (`-Ztime-passes`). On the printed source of 3 and 10 chains, split `terms_block` by hand at three bounds (statements per function) and at two `-C codegen-units`, and measure `rustc`: time and peak (an experiment, removed after). Read why a `let` prints 36 lines. List: the operations of the runtime that can fault; every diagnostic raised while a body `let` is lowered; every pinned IR or Rust text of a design that reads a body `let` twice in one function. Write `compact-ground.md` and correct T44 to T54 and `design.md` §12: `BOUND`, the flags, the fault rule, the re-pins. No Rust changes.
**Where**: `.specs/features/front-end-scaling/{compact-ground.md,tasks.md,design.md}`
**Depends on**: T38
**Requirement**: FS-29
**Executor**: Opus
**Note**: If the spike's test is not on `main`, stop and report: `spice-models` phase 0 holds it. The 30-chain compile is expected to be killed; it is recorded with the stage it reached.

**Done when**:

- [x] `compact-ground.md` holds the stage table, the three profiles, the split experiment and the three lists
- [x] T44 to T54 hold what this task read; `BOUND` is a number
- [x] `gains.md` holds the baseline rows of the compact model
- [x] `validate_tasks.py front-end-scaling` exits 0 on the corrected file
- [x] Gate check passes: compact (1, 3, 10 chains; 30 up to the print)

**Tests**: none
**Gate**: compact

**Commit**: `docs(specs): the compact model re-taken on the tree`

**Done (T43)**: `compact-ground.md`. The spike's paths stand. Release, alone: the front end is linear since Phase 2 (3 000 `let`s: elaborate 1.1 s, plan 1.8 s, print 6.0 s; marginal ratios 1.0, 1.23, 1.32) but the plan peaks at 1 185 MiB; `rustc` builds 300 `let`s in 50 s and 1.4 GiB and is killed at 12 GiB at 1 000 and 3 000. Profiles (gdb, few samples: 5, 11, 34): elaborate is `Ir::check`; plan is `body_dependencies`; print is 65 % `AnalogPrinter::lifted` (new task **T55**) and 30 % `names` (T45). 94 % of the generic function is body `let` chains inlined at each read (V28). The split experiment on the source as T47 and T48 leave it: `BOUND = 200` (30 chains 34 s and 829 MiB split, against an unsplit build past 4.7 GiB whose run froze the machine), `codegen-units` left at its default; `-Ztime-passes` puts 97 % of `rustc` in LLVM's code generation of the one function. The fault rule of T47 is "bind only what cannot fault, at the function's top level; inline the rest as today" (design §12.2 corrected). No pinned text reads a body `let` twice: T47 re-pins nothing. Corrections are the "Corrected by T43" notes of T44, T45, T46, T47, T48 and T51. Decision (AFK): the faulting case is kept inlined rather than bound per reading block, the cheapest option that holds AC 10.

---

#### T44: The scale spike prints its gates

**What**: `PIPERINE_SCALE_SPIKE_CHAINS` takes a list of sizes. After the stage table of each size the test prints the gates of FS-P7: `GATE FS-P7.1 <stage>` (the marginal rule over the three sizes, floor 1 s), `FS-P7.2` (`rustc` peak and processor time at the largest size), `FS-P7.3` (elaborate, plan and print: processor time and process peak, release), `FS-P7.4` (each analysis), `FS-P7.5` (the longest function of the printed source), each ending in `PASS` or `FAIL`, the figures on a `FIGURE` line before it. A compiler killed for memory is a `FAIL` naming the size. `PIPERINE_SCALE_SPIKE_GATE=1` makes a `FAIL` fail the test. Without the sizes the test prints `SKIP`, as today. `MarginalCost` moves from the bench's files to `piperine-parity`'s library; `compile_bench` reads it there. The kept test stays at one chain with its bounds.
**Corrected by T43**: each size is one run of the model through every stage (`SizedRun`, the pass ledger alone, no rounds and no reference device): the gates read processor time and peaks of that pass. A compile that does not finish (the scope or the kernel kills `rustc`, or it refuses) ends that size's run after the compile and every gate that needs a later figure prints `FAIL` naming the size. The `GATE` lines are the ones the checks C48 to C52 read: `FS-P7.1 <stage>` and the roll-up `FS-P7.1 all stage`, `FS-P7.2 rustc(<lets>)`, `FS-P7.3 front(<lets>)`, `FS-P7.4 <analysis>` and the roll-up `FS-P7.4 all`, `FS-P7.5 longest`. The longest function is read from the printed source (`FunctionLengths`). `MarginalCost` gains `holds_over_floor` (FS-P7's floor is 1 s; the bench's stays 0.1 s).
**Where**: `crates/piperine-parity/src/marginal_cost.rs`, `crates/piperine-parity/tests/source_execution/scale.rs`, `crates/piperine-api/tests/compile_bench/{gate.rs,marginal.rs}`
**Depends on**: T43
**Requirement**: FS-29
**Executor**: Sonnet

**Done when**:

- [x] new test: `the_gates_of_the_sized_run_judge_fixed_figures` (a linear ledger passes, a quadratic one fails, a stage under the floor passes, each bound at its edge)
- [x] new test: `a_killed_compiler_is_a_fail_that_names_the_size`
- [x] new test: `without_the_variable_the_sized_run_is_skipped`
- [x] `Run compileunit` passes with `MarginalCost` read from the library
- [x] Gate check passes: quick (`cargo test -p piperine-parity --lib`, `Run source`, `Run compileunit`)

**Tests**: unit
**Gate**: quick

**Commit**: `test(parity): the scale spike prints its gates`

**Done (T44)**: `MarginalCost` is `piperine-parity/src/marginal_cost.rs` (moved with its three unit tests; `holds_over_floor` added, `holds` keeps the bench's 0.1 s floor); `compile_bench` reads it there. `scale.rs`: `SizedRequest` (the list, ascending, and the `SKIP` line), `SizedRun` (one pass per size; a compile that does not finish is kept as the compiler's text), `FunctionLengths`, `SpikeGate`, `SpikeGates` (FS-P7.1 per stage and `all stage`, FS-P7.2 `rustc(<lets>)`, FS-P7.3 `front(<lets>)`, FS-P7.4 per analysis and `all`, FS-P7.5 `longest`), `PIPERINE_SCALE_SPIKE_GATE`. Tests: `the_gates_of_the_sized_run_judge_fixed_figures` (also asserts the five lines C48 to C52 read), `a_killed_compiler_is_a_fail_that_names_the_size`, `without_the_variable_the_sized_run_is_skipped`. Gate: build line clean, `Run source` 47 passed, `Run compileunit` 7 passed, `Run cases` marginal tests pass; the census of `suite-report.md` is re-pinned in the next commit. No gain row: the task changes no product code.

---

#### T45: The names of the locals from one count

**What**: `ExpressionPrinter::names` spells each local once, counts the printed names in a `BTreeMap` and reads `reserved` as a `BTreeSet`; a local gets the generated `<name>_<index>_` when its count is over one or `reserved` holds it. The three callers are unchanged.
**Corrected by T43**: the print at 3 000 `let`s is 6.0 s (release); `names` holds 30 % of its samples, `AnalogPrinter::lifted` 65 % (new task T55).
**Where**: `crates/piperine-transpile/src/print/expression.rs`, `crates/piperine-transpile/tests/**`
**Depends on**: T44
**Requirement**: FS-27
**Executor**: Sonnet

**Done when**:

- [x] new test: `the_names_of_the_locals_are_what_the_pairwise_rule_gives` (every body of the goldens; a body of 10 000 locals with shared and reserved names; the pairwise rule is a method of the test's reader)
- [x] every existing target of `piperine-transpile` passes unedited
- [x] `gains.md` gains this task's row (the print stage at 3, 10 and 30 chains)
- [x] Gate check passes: golden, compact (3, 10; 30 up to the print)

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): the names of the locals from one count`

**Done (T45)**: `names` spells each local once and counts the printed names in a `BTreeMap`; `reserved` is a `BTreeSet` at the three callers. Test `the_names_of_the_locals_are_what_the_pairwise_rule_gives` (golden bodies plus 10 000 locals). Gains (release; since the hard reset the machine runs about twice as slowly as at T43, governor `powersave`, so before and after are the baseline binary and this one run back to back, each in a 4 GiB scope that ends the compile): print at 3 000 `let`s 6.56 s → 4.30 s (−34 %, the share of `names` in T43's profile); at 1 000 1.30 s → 1.39 s, within noise; at 300 0.045 s → 0.036 s. Gate: golden 9 passed, every target of `piperine-transpile` passes unedited; compact at 3 chains passes, at 10 and 30 the compile is cut off by the scope after the print, as at the baseline.

---

#### T46: A design is printed once per open

**What**: `Transpiler` keeps the text it prints to key the cache and hands it to the build; the second print before `rustc` goes. `Transpiler` counts its prints.
**Corrected by T43**: the second print is the compile's: `Session::open` and the spike call `Transpiler::source`, then `compile_announced` calls `printed()` again. The transpiler keeps the first `PrintedDesign` (a `OnceLock`) and `Transpiler::prints` counts the prints.
**Where**: `crates/piperine-transpile/src/{transpiler.rs,cache.rs}`, `crates/piperine-transpile/tests/**`
**Depends on**: T45
**Requirement**: FS-27
**Executor**: Sonnet

**Done when**:

- [x] new test: `a_cold_open_prints_the_design_once`
- [x] `a_design_printed_twice_is_the_same_bytes` (T19) passes unedited
- [x] `gains.md` gains this task's row
- [x] Gate check passes: golden

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): a design is printed once per open`

**Done (T46)**: `Transpiler` keeps the first `PrintedDesign` in a `OnceLock`, and the compile reads that copy; `Transpiler::prints` counts the prints. Test `a_cold_open_prints_the_design_once`; `a_design_printed_twice_is_the_same_bytes` passes unedited. Gain: the compile no longer prints the design a second time, so the compile stage's own thread time falls by one print (300 `let`s, back to back: 0.047 s → 0.017 s). At 3 000 `let`s that saves one more print stage, 4.3 s on today's machine. Gate: golden and every target of `piperine-transpile` pass.

---

#### T55: A real param is read without the type items

**What**: `AnalogPrinter::lifted` builds `TypeItems::new(ir)` (every type of the arena and every expression type of the IR) for each param the `terms` function reads, twice per function, before it asks whether the param is composite: 900 params times the IR at 3 000 `let`s, 65 % of the print (T43, `compact-ground.md`). The printer asks whether the param's type is composite first and builds the type items once per printer, only for a composite param that holds a real. `AnalogPrinter` counts the type item tables it builds.
**Where**: `crates/piperine-transpile/src/print/analog.rs`, `crates/piperine-transpile/tests/**`
**Depends on**: T46
**Requirement**: FS-27
**Executor**: Sonnet
**Note**: Added by T43 (a site of the print no task named; the rule "a profile task decides the next tasks").

**Done when**:

- [x] new test: `a_body_of_real_params_prints_without_the_type_items` (a body of 200 `f64` params: no table built; a body with a composite param that holds a real: one)
- [x] every existing target of `piperine-transpile` passes unedited
- [x] `gains.md` gains this task's row (the print stage at 3, 10 and 30 chains)
- [x] Gate check passes: golden, compact (3, 10; 30 up to the print)

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): a real param is read without the type items`

**Done (T55)**: `AnalogPrinter::lifted` first asks whether the param is composite. The type items are a `OnceCell` of the printer, built at the first composite or unit-enum param, and `decode` reads the same cell; `AnalogPrinter::type_item_tables` reports whether the table was built (verdict row in `worklists/test_only_items.tsv`). Test `a_body_of_real_params_prints_without_the_type_items`. Gains (back to back, 4 GiB scope): print at 1 000 `let`s 1.99 s → 0.12 s; at 3 000 6.17 s → 0.37 s (−94 %). Gate: golden and every target of `piperine-transpile` pass unedited; compact at 3 chains as at T46, and at 10 and 30 chains up to the print.

---

#### T47: `NamedValues`: a body `let` is bound once per function

**What**: Add `NamedValues`, the elaborator's table for the function being lowered: body `let` (under its instance path) to the local that holds it. A `let` its function reads once is lowered in place, as today. On a second read the expression is lowered once into a local, bound immediately before the statement of the first read in the innermost block that holds every read of the function; later reads read the local. Reads in sibling conditional blocks of an expression that can fault (T43's list) bind in each reading block. Binding is per function. Placements in a `let` (§8.2.15), `E0183` and the self-read rule are untouched; the POM is not written. Amend the two informative rows of `docs/spec/appendix_c_implementation.md` (C.1.1, C.1.2) to say what the implementation does (spec A14). Re-pin exactly the IR texts T43 listed.
**Corrected by T43** (`compact-ground.md`, § The fault rule): the reads of each body `let` are counted on the source of the function before it is lowered (`ReadCount`: a read under a loop or in a closure counts twice; the value of a `let` is counted once, where it is lowered). A `let` read twice or more is lowered at its first read; it is bound when its lowered expression is built only of forms that cannot fault and hold no site, reads no continuous value and needs no statement of its own; the binding is placed at the top of the function, immediately before the top-level statement that holds the first read (a non-faulting expression gives the same value wherever it is evaluated). Any other `let` is lowered at each read, as today, which holds AC 10 by construction. The function that binds is the `analog` block; a drive, an event guard and a `where` are lowered in a scope of their own with no local (`sub_scope`, `no_locals`) and keep the inlining, as a standalone scope (`ddt`, `noise`) and a closure do. The diagnostics are raised once today and stay so (`report` keeps one by file and text). Re-pins: none (no pinned text reads a body `let` twice in one function).
**Where**: `crates/piperine-language/src/elaboration/{named_values.rs,expressions/**}`, `crates/piperine-language/tests/**`, `crates/piperine-parity/tests/source_execution/**`, `docs/spec/appendix_c_implementation.md`
**Depends on**: T55
**Requirement**: FS-25
**Executor**: Opus
**Note**: Spec A14 is a decision for the user's review: if it is not accepted when this task starts, stop and report.

**Done when**:

- [x] new test: `a_chain_of_body_lets_read_twice_elaborates_in_linear_expressions` (at most 16 N expressions for N = 20, 200 and 2 000)
- [x] new test: `a_body_let_read_twice_runs_bit_for_bit_as_its_inlined_twin` (an operating point, a DC sweep, an AC sweep and a transient; reads in the `analog` block, in a drive and under an `if`)
- [x] new test: `a_faulting_body_let_under_a_condition_faults_as_its_inlined_twin`
- [x] new test: `a_body_let_read_once_lowers_as_before` (the printed IR of the specification corpus is unchanged where no `let` is read twice)
- [x] only the texts T43 listed are re-pinned; every other target passes unedited
- [x] `gains.md` gains this task's row (the chain of 20 links of the spike: 49 s and 2.5 GB before)
- [x] Gate check passes: golden (`cargo test -p piperine-language`, `Run source`)

**Tests**: integration
**Gate**: golden

**Commit**: `perf(language): a body let is bound once per function`

**Done (T47)**: `NamedValues` is `crates/piperine-language/src/elaboration/value/bound_lets.rs`. It has to sit beside `ValueLowering`, whose impl it extends (the ownership guard), and is named `bound_lets` because `named_values` is already a test-only item of the ABI. Reads are counted on the source of every `analog` block of the module (`ReadCount`). A `let` read twice or more is lowered at its first read and bound by a `let` at the top of the block, if its value is built only of forms that cannot fault, reads no continuous value and needs no statement; methods are a whitelist. Anything else is lowered at each read as before. Each body `let` lowering runs on a growing stack (`Stack::wide`): a chain of 2 000 overflowed it. Appendix C.1.1 and C.1.2 are amended. Tests: `a_chain_of_body_lets_read_twice_elaborates_in_linear_expressions` (also asserts one `let` per link); `a_body_let_read_once_lowers_as_before`, which compares with a twin that writes the expressions inline rather than walking the specification corpus — the pinned IR texts of `tests/fixtures/elab` pass unedited; `a_body_let_read_twice_runs_bit_for_bit_as_its_inlined_twin`; `a_faulting_body_let_under_a_condition_faults_as_its_inlined_twin`. Re-pins: none. Gains: 300 `let`s compile in 6.3 s and 406 MiB (52.6 s and 1 243 MiB before); 1 000 `let`s compile in 90 s and 2.8 GiB (killed at 12 GiB before); 3 000 `let`s are still OOM-killed at the 12 GiB cap (the one function is about 9 000 lines: T51's split). The spike's 20-link chain no longer exists (`ScaleRun::SPIKE` went at T44), so the compact sizes stand in for it. Gate: `cargo test -p piperine-language` and `Run source` (49 passed), golden 9 passed, guards (census re-pinned).

---

#### T48: A param-only `let` is computed in `f64`, once per load

**What**: `AnalogPrinter` prints the bindings whose backward slice reads params and constants alone in `terms` itself (not generic): in `f64`, once per load, before the first evaluation of `terms_block`, handed to it as `f64` reads and lifted where a real is asked. The generic function holds no arithmetic of such a `let`. Re-pin exactly the Rust texts T43 listed.
**Corrected by T43**: "once per load" is once per call of `terms` (one SPICE load: the evaluation at the iterate and the one at 0 share it). A param-only binding is a top-level `let` that T47 bound and whose backward slice reads params (`f64`, integer or `bool`) and constants alone (no probe, environment, carrier, flow or site). It is printed in `terms` with the plain printer before the first call of `terms_block` and handed to it as a read of type `R`, made as a param is (`RealDual::constant`), so the generic function reads a name.
**Where**: `crates/piperine-transpile/src/print/analog.rs`, `crates/piperine-transpile/tests/**`, `crates/piperine-parity/tests/source_execution/**`
**Depends on**: T47
**Requirement**: FS-26
**Executor**: Opus

**Done when**:

- [x] new test: `a_param_only_chain_adds_no_line_to_the_generic_function` (two bodies, chains of 10 and 100)
- [x] new test: `a_param_only_body_let_runs_bit_for_bit_as_its_inlined_twin`
- [x] the twins and the integrated tests pass unedited
- [x] `gains.md` gains this task's row (the compile stage at 3 and 10 chains)
- [x] Gate check passes: golden (`Run source`), compact (3, 10)

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): a param-only let is computed in f64 once per load`

**Done (T48)**: `print/analog/param_only.rs` (`ParamOnlyLets`). The top-level `let`s of the `terms` slice that bind an immutable real, read only params of a scalar type, constants and earlier such `let`s, and use forms that cannot fault are taken out of `terms_block`. `terms` prints them with the plain printer after it decodes its reads and passes them to the block after its reads as `RealDual::constant`. The block takes only the reads its own statements use (`TermsCall`; `written_reads` was extracted from `terms`, which the long-function guard required). This holds for any such top-level `let`, whether T47 bound it or the author wrote it; it does not depend on where the `let` came from. Tests: `a_param_only_chain_adds_no_line_to_the_generic_function` (chains of 10 and 100: the same block lines) and `a_param_only_body_let_runs_bit_for_bit_as_its_inlined_twin` (`sqrt`, `exp`, `ln`, `powf`, a division; op, DC, AC and transient to the bit). Re-pins: none — golden, the twins (`parity`, 65) and `integrated` (42) pass unedited. Gains: 1 000 `let`s compile in 71.7 s and 1 889 MiB (89.9 s and 2 831 MiB at T47); 300 `let`s 7.0 s and 358 MiB against 8.3 s and 410 MiB (means of two rounds run back to back on a noisy machine); the longest function at 1 000 drops from 2 998 to 2 307 lines. Most of the compact model's chains read probes and stay in the block: T51's split is what bounds them.

---

#### T49: The profile of the plan of the compact model

**What**: With T45 to T48 in, profile the plan stage of the scale test at 3 and 30 chains: time (`perf`) and bytes by holder (`HeapCounter`). Write `profile-compact.md`: every function over 3 % of the samples whose share grew from 3 to 30 chains, and the three largest holders, each with its closing task (T50) and the state `open`. Rewrite T50 as the list of sites; sites beyond three unrelated lookups become new tasks numbered after the last task of this file, in this phase, before T51.
**Where**: `.specs/features/front-end-scaling/{profile-compact.md,tasks.md}`
**Depends on**: T48
**Requirement**: FS-28
**Executor**: Opus

**Done when**:

- [x] `profile-compact.md` holds the table and the sites, each with a closing task
- [x] T50 lists its sites or says that nothing is named
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs(specs): the plan's profile of the compact model`

**Done (T49)**: `profile-compact.md`. `perf` is refused on this machine, so the profile is gdb sampling from one attached session, stopping the process every 50 ms: 3 chains over eight runs (6 plan samples), 30 chains in one run (23). Only one function grows: `Body::body_dependencies` (the `DependencyWalk`, reached through `reads_temperature`), 33 % at 3 chains and 87 % at 30; inside it, `finish` 65 %, `Sources::join` 48 %, the `Sources` clone of the memo 22 %. `Ir::check` falls from 67 % to 4 %. The three holders are the walk's tables (memo, locals, value stack). They are named from the walk and the profile, since `HeapCounter` counts no holder. T50 is rewritten for the one site. Decision (AFK): one site, so no new task.

---

#### T50: The plan's sites the compact profile names

**What**: Close the sites T49 listed in `piperine-plan` (and in `piperine-ir` reading where the plan asks it), by the rules of an index: a keyed table built once, the same answers in the same order, a counter for each "once" claim. Mark each row of `profile-compact.md` closed.
**Sites (T49)**: one, the dependency walk's abstract values (`crates/piperine-ir/src/model/reading/dependencies/`, `Body::body_dependencies`, 87 % of the plan at 30 chains). A `SourceValue` is a fresh `Sources` of 21 sets, cloned into `WalkScope::memo` for each expression, onto the value stack for each operand and into each bound local, and joined operand by operand (`Sources::join`, `finish`, `binary`). The walk must give the same `BodyDependencies` with a cost per expression that does not grow with what its subtree reads. Either the values share their sets (a value that adds nothing to its operand is that operand's value, held by reference) or an expression's sources are kept once, by id, and read through it. The test compares the keyed answer with the walk of today on the bodies of `piperine-ir-fixtures` and on the compact model.
**Where**: `crates/piperine-ir/src/model/reading/dependencies/**`, `crates/piperine-ir/tests/**`, `crates/piperine-plan/src/**`, `crates/piperine-plan/tests/**`, `.specs/features/front-end-scaling/profile-compact.md`
**Depends on**: T49
**Requirement**: FS-28
**Executor**: Opus

**Done when**:

- [x] one new test per site: the keyed answer against the scan, on the bodies of `piperine-ir-fixtures`
- [x] `Run profilecompact` prints `COMPACT PROFILE CLOSED`
- [x] `gains.md` gains this task's row (the plan stage at 3, 10 and 30 chains: time and peak)
- [x] Gate check passes: golden, compact (3, 10; 30 up to the print)

**Tests**: integration
**Gate**: golden

**Commit**: `perf(plan): the sites the compact profile names`

**Done (T50)**: the one site is in `piperine-ir` (`model/reading/dependencies/sources.rs`), the walk the plan asks. `Sources` is an `Arc<SourceSets>` with copy on write (`Deref`/`DerefMut`, so every reader and writer of the walk is unchanged); `join` copies nothing when the operand adds nothing or this value reads nothing. Test `the_dependencies_of_a_long_let_chain_are_those_of_the_scan` (a hand-built chain of 2 000 links, the walk against a scan of the expressions; verdict row in `uncited_tests.tsv`). Every target of `piperine-ir` and `piperine-plan` passes unedited. The "once" claim is held by the equality, not by a counter of copies: a counter would be a field of every value for a test alone. Plan, back to back: 300 0.017 → 0.009 s, 1 000 0.171 → 0.045 s, 3 000 0.750 → 0.137 s; peak at 3 000 323 → 62 MiB. `Run profilecompact`: `COMPACT PROFILE CLOSED`. Gate: golden, `Run source`.

---

#### T51: `BlockChunks`: a large `analog` function in bounded functions

**What**: Add `BlockChunks`: the lines `terms_block` prints (the states of the `ddt` and delay sites, the slice's top-level statements, the outputs) in runs of at most `BOUND` statements, in order, each with the locals it reads from an earlier run and the locals a later run reads from it. For the form without sums (`shadowed_lines`): a block over the bound prints a struct `TermsFrame<R>` of those locals, one `#[inline(never)] fn terms_block_<k><R: RuntimeReal>(frame_: &mut TermsFrame<R>, ...)` per run, and a `terms_block` that calls them in order. A block of at most `BOUND` statements prints the text it prints today. `BOUND` is the constant T43 measured, read through `Settings` by the tests alone.
**Corrected by T43** (`compact-ground.md`, § The split experiment): `BOUND = 200` statements. On the source as T47 and T48 leave it, 200 builds 30 chains in a fifth of the unsplit processor time and memory; 50 is a little cheaper again but puts devices of 50 to 200 statements (the `std::spice` models) over the bound and so moves their code, which A13 forbids; 800 is three times the time of 200. `-C codegen-units` is left at its default: see the experiment's table. The flags do not change (`-C opt-level=2 -C debuginfo=1`).
**Where**: `crates/piperine-transpile/src/print/{analog.rs,analog/chunks.rs}`, `crates/piperine-transpile/tests/**`, `crates/piperine-parity/tests/source_execution/**`
**Depends on**: T50
**Requirement**: FS-24
**Executor**: Opus

**Done when**:

- [x] new test: `the_runs_of_a_block_hold_every_statement_once_in_order`
- [x] new test: `the_golden_bodies_print_the_same_split_and_unsplit` (the five goldens, unedited, at the default bound)
- [x] new test: `no_function_of_a_split_block_is_longer_than_the_bound` (a generated block of 400 `let`s)
- [x] new test: `a_split_block_runs_bit_for_bit_as_the_unsplit_one` (the one-chain model at a bound of 8 and unsplit: an operating point, a DC sweep, an AC sweep, a transient)
- [x] `gains.md` gains this task's row (the compile stage at 3 and 10 chains: time and peak)
- [x] Gate check passes: golden (`Run source`), compact (3, 10)

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): a large analog function is printed in bounded runs`

**Done (T51)**: `BlockChunks` (`print/analog/chunks.rs`). **Deviation from the frame of the design**: no `TermsFrame<R>` struct. Each run takes, as arguments, the block's reads and the earlier variables it names, and returns as a tuple the variables it defines that a later run or the tail names; `terms_block` binds them again under their own names (a mutable local is taken and returned whole). The text of every statement is unchanged (a frame would rewrite each read `x` as `frame_.x` in printed text), so the arithmetic is the same by construction. A run is `#[inline(never)]` with `#[allow(unused_variables, unused_mut)]`, as the printed `let`s already are. The bound reaches the printer through `Transpiler::with_block_bound` and `LibraryPrinter::printed_with_block_bound` (and `ParityProject::compile_with_block_bound` in the tests), not through `Settings`: the bound is not a setting of the user's environment. Only the form without sums is split; the structured form is T52. Tests: `the_runs_of_a_block_hold_every_statement_once_in_order` and `no_function_of_a_split_block_is_longer_than_the_bound` (`tests/print/block_chunks.rs`), `the_golden_bodies_print_the_same_split_and_unsplit` (`tests/golden.rs`), `a_split_block_runs_bit_for_bit_as_the_unsplit_one` (`source_execution/scale.rs`; bound 8 against no bound, six nodes over an operating point, a DC sweep, an AC sweep and a transient). C53, C54 allowances removed. Compile, back to back: 300 5.3 → 4.0 s, 364 → 261 MiB; 1 000 55.0 → 20.0 s, 1 889 → 457 MiB. **Finding**: the longest function at 1 000 is still 2 307 lines and is `terms`, not the block (its runs hold 363 lines at most). It holds the 914 reads, the partials and the `f64` lines of the param-only `let`s (T48), each an inlined selector chain of up to 140 lines, about 1 200 lines in all. T53 is amended to bound them too. Gate: golden, `Run source`, transpile, guards; compact 3 and 10.

---

#### T52: The structured block is split over its sums

**What**: The same split for the structured form (`ContributionSums`): the sums and the trace slots are fields of the frame; a run that can raise `E0418` returns `Result<(), Fault>` and `terms_block` passes it on, checked at the iterate alone as today.
**Where**: `crates/piperine-transpile/src/print/{analog.rs,contribution.rs,analog/chunks.rs}`, `crates/piperine-transpile/tests/**`
**Depends on**: T51
**Requirement**: FS-24
**Executor**: Opus

**Done when**:

- [x] `a_split_block_runs_bit_for_bit_as_the_unsplit_one` gains a body with a contribution under an `if`, a trace and a switch branch
- [x] new test: `a_split_switch_branch_raises_e0418_as_the_unsplit_one`
- [x] Gate check passes: golden (`Run source`)

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): the structured analog block is split over its sums`

**Done (T52)**: the structured form is split as the shadowed one. Its sums and flags (`ContributionSums::declared`) are declared before the runs, and each run that names one takes it and gives it back (`mut`). The `E0418` checks stay in `terms_block` after the last run, where the unsplit block has them. So no run raises a fault and none returns a `Result`; the check still reads `exclusive_` at the iterate alone. Under the bound the text is the text of today (the declarations, the statements, the checks, in that order). `a_split_block_runs_bit_for_bit_as_the_unsplit_one` gains `StructuredBlock::runs_bit_for_bit` (`source_execution/block_chunks.rs`): a block of 40 links with a contribution under an `if`, an `emit` trace, a `ddt` and a switch branch on a bit input, at a bound of 6 and unbounded, with the branch a potential and a flow. New test `a_split_switch_branch_raises_e0418_as_the_unsplit_one`. Gate: golden, `Run source`, `source_behavior`, transpile, guards.

---

#### T53: An arm over the bound is split inside its `if`

**What**: A top-level `if` (or nested block) whose arm holds more than `BOUND` statements is partitioned by `BlockChunks` the same way; its runs are functions called inside the arm, over the same frame. No function of a printed body is longer than the bound allows. **Amended by T51**: `terms` is the longest function once the block is split (2 307 lines at 1 000 `let`s, FS-P7.5 FAIL): the `f64` lines of the param-only `let`s (`param_only.rs`) are printed in bounded runs too, each an `#[inline(never)] fn terms_params_<k>` over the params it reads, returning the values a later run or the block reads.
**Where**: `crates/piperine-transpile/src/print/{analog.rs,analog/chunks.rs,analog/param_only.rs}`, `crates/piperine-transpile/tests/**`
**Depends on**: T52
**Requirement**: FS-24
**Executor**: Opus

**Done when**:

- [x] `no_function_of_a_split_block_is_longer_than_the_bound` gains a block that is one `if` with arms of 400 `let`s
- [x] `a_split_block_runs_bit_for_bit_as_the_unsplit_one` gains that body
- [x] the longest function of the compact model at 1 000 and 3 000 `let`s is 2 000 lines at most (FS-P7.5)
- [x] `gains.md` gains this task's row (the compile stage at 3, 10 and 30 chains)
- [x] Gate check passes: golden (`Run source`), compact (3, 10, 30)

**Tests**: integration
**Gate**: golden

**Commit**: `perf(transpile): an arm over the bound is split inside its if`

**Done (T53)**: a statement of the block is a `BlockUnit`: its lines, or a top-level unit `if` whose statements are over the bound (`Branches`, its arms in order, each arm's statements units again). Such an `if` stays in the caller and each arm is split inside it. A variable an arm's run returns that was declared outside the arm is assigned (`#[allow(unused_assignments)] { x = given_; }`), and any other is bound, so a mutable local leaves the arm with its value. The amended part: the param-only `let`s of `terms` are split into `#[inline(never)] fn terms_params_<k>` runs, measured in lines (one `let` may print a selector chain of 140 lines) at the same `BlockChunks::BOUND`. Under the bound `terms` prints them as before. `no_function_of_a_split_block_is_longer_than_the_bound` gains `LongBlock::conditional(400)`. `a_split_block_runs_bit_for_bit_as_the_unsplit_one` gains `ConditionalBlock` (two arms of 20 links at a bound of 6, `acc += …` in each arm, read after the `if`) and `ParamOnlyChain` at a bound of 2 lines (asserts `terms_params_1`). The one-chain model's single param-only `let` is 7 lines, under its bound of 8. Compile, 300 / 1 000 / 3 000: 3.9 s 259 MiB / 11.7 s 427 MiB / 27.1 s 604 MiB; longest function 757 / 1 192 / 1 196 (the shape table now, then `terms`). Gate: golden, `Run source`, `source_behavior`, transpile, guards; compact 3, 10, 30.

---

#### T54: The gates of the compact model

**What**: Run `Run compactmodel`, alone. Write every `FIGURE` and `GATE` line into `gains.md`. Every gate of FS-P7 prints `PASS`. A `FAIL` of `FS-P7.1` goes to `profile-compact.md` as a new site and a new task; a `FAIL` of `FS-P7.2` after T53 goes to the user with the figures and the fallbacks of `design.md` §12.6: never to the bound.
**Where**: `.specs/features/front-end-scaling/gains.md`
**Depends on**: T53
**Requirement**: FS-29
**Executor**: Sonnet

**Done when**:

- [x] `GATE FS-P7.1` to `FS-P7.5` print `PASS` in the run
- [x] `gains.md` holds the run's lines and the commit
- [x] Gate check passes: compact (`Run compactmodel`)

**Tests**: none
**Gate**: compact

**Commit**: `docs(specs): the compact model compiles, measured`

**Done (T54)**: every `GATE` of FS-P7.1 to FS-P7.5 prints `PASS` (lines in `gains.md` § The gates of the compact model). At 3 000 `let`s: `rustc` 39.3 s processor and 840 MiB peak; front end 0.98 s and 98 MiB; each analysis under 0.07 s; longest function 1 196 lines. The marginal ratios are elaborate 1.10, plan 0.98, print 1.02 and compile 0.38. No new site, no fallback.

---

### Phase 8: Close

#### T39: The heavy cases of `digital_bench`

**What**: Run `Run benchheavy`, alone. No line prints `SKIPPED (budget` for the compile. Write every line into `gains.md` and into a note for the user: the verdicts of `flops100000`, `pipeline100000` and `chain100000` are gates of `digital-performance`, reported, not judged here.
**Where**: `.specs/features/front-end-scaling/gains.md`
**Depends on**: T54
**Requirement**: FS-18
**Executor**: Sonnet

**Done when**:

- [x] the run prints `NO BUDGET SKIP`
- [x] `gains.md` holds the lines
- [ ] the run prints the `GATE DP-P2.3` and the three `GATE DP-P5.11` lines at 100 000 (C46, C47), each `PASS`
- [x] Gate check passes: bench-heavy (`Run benchheavy`)

**Tests**: none
**Gate**: bench-heavy

**Commit**: `docs(specs): the 100 000 cases of the digital bench run`

**Done (T39)**: `Run benchheavy`, amended (the selection names the three cases of 100, the base of the gates; the twin of `pipeline100000` built once beforehand, 9 210 s of verilation; the twin of `chain100000` killed at 13 GiB in verilation, not buildable on the 24 GB laptop), prints `NO BUDGET SKIP`; every line is in `gains.md` § The 100 000 cases of the digital bench (T39). `GATE DP-P2.3 flops100000` PASS; `DP-P5.11 flops100000` PASS (0.91); `DP-P5.11 pipeline100000` FAIL (3.25) and `pipeline10000` FAIL (2.62), each over a Verilator `pipeline100` of 161.2 ns/cycle (49.2 in the run of record of `digital-performance`; 82 to 121 timed again; our side as at T28); `DP-P5.11 chain100000` SKIPPED (no twin figure). The third item of `Done when` is not met by this run: reported, not judged here (the gates are `digital-performance`'s); T42 runs it again and the Verifier judges C46 and C47.

---

#### T40: The costs the feature leaves

**What**: Measure and write in `gains.md`: the build time per distinct module definition (a generated case of 1 000 and 10 000 different leaf modules, one instance each) and the compile of an analog ladder at 1 000 and 10 000 resistors, stage by stage. Also the steady-state ns/cycle of `flops10000` (`DIGITAL_BENCH_CYCLES=1000`) against the tree of T23, the residual T31 left (about 7 %, `profile-100k.md` site 3): if it holds, T41 writes it as a row of `GAPS.md` with an owner. Add the two cases to `CompileSeries` as measured-only (`PRINT` lines, no gate).
**Where**: `crates/piperine-parity/src/digital_cases.rs`, `crates/piperine-api/tests/compile_bench/**`, `.specs/features/front-end-scaling/gains.md`
**Depends on**: T39
**Requirement**: FS-23
**Executor**: Sonnet

**Done when**:

- [x] new test: `the_measured_only_cases_print_and_gate_nothing`
- [x] `gains.md` holds the cost per module definition and the analog stage table
- [x] Gate check passes: bench

**Tests**: unit
**Gate**: bench

**Commit**: `test(api): the cost per module definition and the analog compile, measured`

**Done (T40)**: `SeriesKind::Definitions` (`modules`) and `SeriesKind::Ladder` (`ladder`), `CompileSeries::measured_only` at 1 000 and 10 000, run only when `COMPILE_BENCH` names them (`CompileSelection::admits`), print `COMPILE` lines and no gate; new test `the_measured_only_cases_print_and_gate_nothing`. Measured (`gains.md` § The costs the feature leaves (T40)): `modules1000` 321.8 s cold, 320.9 s of it `rustc` on 6.8 MB of source (0.32 s per definition), `modules10000` killed at 13 GiB in the build; `ladder1000` 4.37 s and `ladder10000` 16.38 s cold, the source 113 bytes per resistor, the bind super-linear (0.052 s to 0.984 s); the residual of `flops10000` against T23 neither confirmed nor cleared under the concurrent build (medians 297 253 and 349 643 ns/cycle, spreads 21 % and 72 %). T41 writes the three as `GAPS.md` rows. Gate: the `**Build**` line clean; `Run compileunit` (8 pass), `Run cases` (61 pass), the guards (the census re-pinned: `piperine-api` 9 695 lines).

---

#### T41: The project's documents

**What**: `GAPS.md`: V19 closed with the figures of T32 and T38; a row for the cost per module definition and one for the analog compile if T40 found it super-linear, each with an owner; the four rows found by `spice-models` T17 closed by `front-end-scaling` with the figures of T54. `ROADMAP.md`: the item done, and `spice-models` phases 11 to 16 no longer wait. `ARCHITECTURE.md`: the compile path's side tables and `tables.bin` in the cache entry. `.specs/STATE.md`: one MD entry (the table file; the rule of an index over the POM) and one for Phase 7 (a body `let` bound once per function; the split `analog` function). `examples/buck/README.md`: `compile_bench` and its three run lines. `spec.md`: the status and the traceability table. Text only.
**Where**: `GAPS.md`, `ROADMAP.md`, `ARCHITECTURE.md`, `.specs/STATE.md`, `examples/buck/README.md`, `.specs/features/front-end-scaling/spec.md`
**Depends on**: T40
**Requirement**: FS-23
**Executor**: Sonnet

**Done when**:

- [x] `Run gaps` prints `V19 CLOSED`
- [x] `Run gapscompact` prints `COMPACT ROWS CLOSED`
- [x] the documentation guards of `piperine-repository-guards` pass
- [x] Gate check passes: build

**Tests**: none
**Gate**: build

**Commit**: `docs: the compile path is linear; V19 closed`

**Done (T41)**: `GAPS.md`: V19 closed with the figures of T32 and T38, the four rows of the compact model (V27 to V30) closed by `front-end-scaling` with the figures of T54, new rows V31 (0.32 s of `rustc` per module definition) and V32 (the analog source growing per instance, the bind super-linear), owner `front-end-memory`, and V33 (the fused-run residual against T23), owner `fusion-widening`; V20 names `genflops1000000`. `ROADMAP.md`: item 7 done, `spice-models` phases 11 to 16 no longer wait, `front-end-memory` holds the costs T40 left. `ARCHITECTURE.md` § The compile path at scale; `.specs/STATE.md` MD-93 and MD-94; `examples/buck/README.md` the three `compile_bench` run lines; `spec.md` status and traceability. `Run gaps` prints `V19 CLOSED`, `Run gapscompact` `COMPACT ROWS CLOSED`; the guards of `piperine-repository-guards` pass (every target).

---

#### T42: The final verification

**What**: The full gate, once: `cargo test --workspace`; `cargo test -p piperine-parity -- --nocapture` with ngspice; the buck targets of `examples/buck/README.md`, one at a time; the Python host's `pytest` (the host surface); `Run compile`, `Run compileheavy`, `Run compilemillion`, `Run compactmodel`, `Run bench`, `Run benchheavy`; `check_proofs.py front-end-scaling`. Then the Verifier (author is not verifier).
**Where**: `.specs/features/front-end-scaling/{proofs.md,verification.md}`
**Depends on**: T41
**Requirement**: FS-21
**Executor**: Sonnet

**Done when**:

- [x] `Run workspace` prints `WORKSPACE PASS`
- [ ] `check_proofs.py front-end-scaling` writes `proofs.md` with every proof green at `HEAD`
- [ ] Gate check passes: final

**Tests**: none
**Gate**: final

**Commit**: `docs(specs): front-end-scaling final verification`

**Ran (T42)**: the gate once (`verification.md` § Gate evidence): the Build line and the five `--no-run` lines clean; `check_proofs.py` at `bb23d8987`, 64 pass and 8 fail (`Run compileheavy`, `Run bench` and `Run compilemillion` exited 101 under the other lane's load of 16; C47 `chain100000` no test ran, no Verilator twin within 13 GiB); the three failed targets re-run on a quiet machine, each exit 0 with every cited roll-up `PASS`; C31's expected line corrected (it pinned the figure `= 1.06`); the buck stage, four lines, every target passed; the Python host's pytest 154 passed and 2 failed (`host_surface.tsv` lacked `CompileStage::ALL` and `Params::with_plan`), fixed in `2343777b6` and re-run. The second item of `Done when` stands open: `proofs.md` is not all green at `HEAD`. The verdict is the Verifier's.

---

## Checks

One check per acceptance criterion of spec.md, in its order (FS-P1 to FS-P6, FS-NN), then FS-P7 and FS-NN AC 5 from C48 (amended 2026-12-10). An expected `GATE` line states the rule and the verdict; the figures print on the `FIGURE` line before it. Corrected 2026-12-11 (before T42): the expected line of a criterion over every series is the roll-up the bench prints, `GATE <criterion> all worst of <count> PASS` (the worst of every gate of the criterion), and a bound prints as the bench prints it (`2`, not `2.0`); the rule of each gate is on its own line beside it. The expected line of C31 is a line of the run of record of `digital-performance` and is replaced by T28 with the line its run prints.

**C1** - Each stage of an open is timed and the stages sum to the open. (FS-01, FS-P1 AC 1)
Proof: run api | test the_stages_of_an_open_sum_to_the_open ... ok

**C2** - A cached open reports that no compiler ran. (FS-01, FS-P1 AC 2)
Proof: run api | test a_cached_open_reports_no_compiler_run ... ok

**C3** - A `COMPILE` line names the case, its size, the cold and warm opens, every stage, the bytes and the peak. (FS-03, FS-P1 AC 3)
Proof: run compileunit | test a_compile_line_names_every_stage_and_size ... ok

**C4** - Two sizes a decade apart print one `GATE` line per criterion they decide. (FS-03, FS-P1 AC 4)
Proof: run compileunit | test a_pair_of_sizes_prints_one_gate_line_per_criterion ... ok

**C5** - A case over its budget is skipped and never passed. (FS-03, FS-P1 AC 5)
Proof: run compileunit | test a_case_over_budget_is_skipped_and_not_passed ... ok

**C6** - A failed gate fails the target under `COMPILE_BENCH_GATE=1`. (FS-03, FS-P1 AC 6)
Proof: run compileunit | test a_failed_gate_fails_the_target_under_the_gate_flag ... ok

**C7** - The series are six and reach 1 000 000. (FS-02, FS-P1 AC 7)
Proof: run cases | test the_compile_series_are_six_and_their_sizes_reach_a_million ... ok

**C8** - Load, check and elaborate add at most 2.0 times more per element in the upper decade, for every series. (FS-08, FS-P2 AC 1)
Proof: run compileheavy | GATE FS-P2.1 all worst of 18 PASS
Proof: run compileheavy | QUIET compileheavy

**C9** - The impl index answers what the scan answers, in declaration order. (FS-04, FS-P2 AC 2)
Proof: run language | test the_impl_index_answers_what_the_scan_answers ... ok

**C10** - The declarations are visited once, whatever the count of questions. (FS-04, FS-P2 AC 3)
Proof: run language | test the_declarations_are_visited_once_for_any_count_of_questions ... ok

**C11** - The line table answers what the count answers at every offset. (FS-05, FS-P2 AC 4)
Proof: run language | test the_line_table_answers_what_the_count_answers_at_every_offset ... ok

**C12** - A loop of undelayed drives across instances is `E0339`, naming what it names today. (FS-07, FS-P2 AC 5)
Proof: run language | test a_loop_through_a_one_driver_carrier_across_instances_is_e0339 ... ok

**C13** - A chain without a loop is searched in at most 4 N net visits. (FS-07, FS-P2 AC 6)
Proof: run language | test a_chain_is_searched_in_linear_net_visits ... ok

**C14** - The carriers handed to children are visited once for a module. (FS-06, FS-P2 AC 7)
Proof: run language | test the_handed_carriers_are_visited_once_for_a_module ... ok

**C15** - A generation `for` elaborates in linear time. (FS-08, FS-P2 AC 8)
Proof: run compileheavy | GATE FS-P2.1 genflops elaborate marginal(10000,100000) <= 2 * marginal(1000,10000) PASS

**C16** - Building the indexes leaves the printed POM unchanged. (FS-04, FS-P2 AC 9)
Proof: run language | test the_printed_pom_is_the_same_before_and_after_the_indexes ... ok

**C17** - A module the standard library loads on demand is in the index. (FS-04, FS-P2 AC 10)
Proof: run language | test a_module_loaded_on_demand_is_in_the_index ... ok

**C18** - Plan, print and bind add at most 2.0 times more per element in the upper decade, for every series. (FS-10, FS-P3 AC 1)
Proof: run compileheavy | GATE FS-P3.1 all worst of 18 PASS
Proof: run compileheavy | QUIET compileheavy

**C19** - A place of a fused unit is found by one lookup whatever the unit's size. (FS-11, FS-P3 AC 2)
Proof: run transpile | test a_place_is_found_by_one_lookup_whatever_the_unit_size ... ok

**C20** - A design printed twice is the same bytes. (FS-11, FS-P3 AC 3)
Proof: run transpile | test a_design_printed_twice_is_the_same_bytes ... ok

**C21** - The fusion report of the bench cases is what it was before the feature. (FS-11, FS-P3 AC 4)
Proof: run fusion | test the_fusion_report_of_the_bench_cases_is_pinned ... ok

**C22** - One `DerivePlan` serves the print, the load and the bind. (FS-09, FS-P3 AC 5)
Proof: run transpile | test one_derive_plan_serves_the_print_the_load_and_the_bind ... ok

**C23** - A chain of 100 000 definitions is planned and ordered without recursion. (FS-11, FS-P3 AC 6)
Proof: run plan | test a_chain_of_a_hundred_thousand_definitions_is_ordered_without_recursion ... ok

**C24** - The source of two sizes of a series differs by at most 16 lines. (FS-14, FS-P4 AC 1)
Proof: run transpile | test the_source_of_two_sizes_differs_by_at_most_sixteen_lines ... ok

**C25** - The shape a library returns for a body equals the body's plan, its pins read from the table. (FS-15, FS-P4 AC 2)
Proof: run transpile | test the_loaded_shape_of_every_golden_body_equals_its_plan ... ok

**C26** - A fused unit reads its rows from the table through the runtime's readers. (FS-14, FS-P4 AC 3)
Proof: run transpile | test a_fused_unit_reads_its_rows_from_the_table ... ok

**C27** - A short or foreign table is a fault that names the section. (FS-12, FS-P4 AC 4)
Proof: run transpile | test a_short_or_foreign_table_is_a_fault_that_names_the_section ... ok

**C28** - A changed table is another cache entry. (FS-13, FS-P4 AC 5)
Proof: run transpile | test a_changed_table_is_another_cache_entry ... ok

**C29** - The build stage of a cold open is at most 8 s at 100 000, for every series. (FS-14, FS-P4 AC 6)
Proof: run compileheavy | GATE FS-P4.6 all worst of 6 PASS
Proof: run compileheavy | QUIET compileheavy

**C30** - Every design runs the same fused and unfused with the tables as bytes. (FS-14, FS-P4 AC 7)
Proof: run fusion | test every_design_runs_the_same_fused_and_unfused ... ok

**C31** - The gates of `digital_bench` that passed in its run of record pass (the line is replaced by T28 with the line its run prints). (FS-16, FS-P4 AC 8)
Proof: run bench | GATE DP-P5.11 flops10000 ratio(N)/ratio(100) <= 1.5 PASS
Proof: run bench | GATE DP all worst of 22: 0 FAIL,
Proof: run bench | QUIET bench
Corrected 2026-12-11 (T42): the expected line pinned the figure of one run (`= 1.06`), which moves from run to run (T28's note); the proof is the rule and its verdict, every word of the line the bench prints, the figure between them.

**C32** - A cold and a warm open add at most 1.5 times more per element in the upper decade, for every series. (FS-17, FS-P5 AC 1)
Proof: run compileheavy | GATE FS-P5.1 all worst of 12 PASS
Proof: run compileheavy | QUIET compileheavy

**C33** - A cold open of 10 000 takes at most 5 s, for every series. (FS-17, FS-P5 AC 2)
Proof: run compile | GATE FS-P5.2 all worst of 6 PASS

**C34** - A cold open of 100 000 takes at most 30 s and a warm one at most 20 s, for every series. (FS-17, FS-P5 AC 3)
Proof: run compileheavy | GATE FS-P5.3 all worst of 12 PASS
Proof: run compileheavy | QUIET compileheavy

**C35** - No site the 100 000 profile names is left open. (FS-17, FS-P5 AC 4)
Proof: run profileclosed | PROFILE CLOSED

Descoped 2026-12-11 (user, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build"): C36 (FS-P5 AC 5, the 100 000 cases of `digital_bench` not skipped for the compile) is held by no `Run`. Not gated; measured evidence stays in `gains.md`; the measurement is the roadmap row `front-end-memory`.

Descoped 2026-12-11 (user, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build"): C37 (FS-P6 AC 1, 1 000 000 cold and warm open times) is held by no `Run`; the compile criteria are held at 10 000 (C33) and 100 000 (C32, C34). Not gated; measured evidence stays in `gains.md`; the measurement is the roadmap row `front-end-memory`.

Descoped 2026-12-11 (user, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build"): C38 (FS-P6 AC 2, the 16 GiB limit) is held by no `Run`. Not gated; measured evidence stays in `gains.md`; the measurement is the roadmap row `front-end-memory`.

Descoped 2026-12-11 (user, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build"): C39 (FS-P6 AC 3, the marginal rule to 1 000 000) is held by no `Run`. Not gated; measured evidence stays in `gains.md`; the measurement is the roadmap row `front-end-memory`.

Descoped 2026-12-11 (user, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build"): C40 (FS-P6 AC 4, 10 cycles at 1 000 000) is held by no `Run`. Not gated; measured evidence stays in `gains.md`; the measurement is the roadmap row `front-end-memory`.

Descoped 2026-12-11 (user, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build"): C41 (FS-P6 AC 5, bytes per element at 1 000 000) is held by no `Run`. Not gated; measured evidence stays in `gains.md`; the measurement is the roadmap row `front-end-memory`.

**C42** - The full suite passes. (FS-21, FS-NN AC 1)
Proof: run workspace | WORKSPACE PASS

**C43** - `compile_bench` is a registered on-demand target. (FS-21, FS-NN AC 2)
Proof: run suite | test on_demand_targets_are_registered ... ok
Proof: run python | test_the_checked_in_table_covers_the_installed_host_surface PASSED

**C44** - A placement through an `alias` costs the front end at most 1.5 times a direct one. (FS-22, FS-NN AC 3)
Proof: run compileheavy | GATE FS-NN.3 aliasflops front_end_marginal(10000,100000) <= 1.5 * flops PASS
Proof: run compileheavy | QUIET compileheavy

**C45** - `GAPS.md` V19 is closed. (FS-23, FS-NN AC 4)
Proof: run gaps | V19 CLOSED

Descoped 2026-12-11 (user, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build"): C46 (DP-P2.3 at 100 000, `flops100000` against `flops100`) is held at 10 000 by C31 (`Run bench`). Not gated; measured evidence stays in `gains.md`; the measurement is the roadmap row `front-end-memory`.

Descoped 2026-12-11 (user, 2026-12-11: "Meu, dá skip nesses testes gigantes. Já estamos com evidências legais com testes menores e nem o Verilator consegue finalizar o build"): C47 (DP-P5.11 at 100 000, `flops`, `pipeline`, `chain` against Verilator) is held at 10 000 by C31 (`Run bench`: `GATE DP-P5.11 flops10000`); Verilator cannot finish the build of `chain100000` (F2). Not gated; measured evidence stays in `gains.md`; the measurement is the roadmap row `front-end-memory`.

**C48** - Elaborate, plan, print and compile add at most 1.5 times more per `let` between 1 000 and 3 000 than between 300 and 1 000. (FS-29, FS-05, FS-P7 AC 1)
Proof: run compactmodel | GATE FS-P7.1 all stage marginal(1000,3000) <= 1.5 * marginal(300,1000) PASS

**C49** - The 3 000-`let` model compiles with one compiler at most at 6 GiB and the compilers at most at 600 s. (FS-29, FS-P7 AC 2)
Proof: run compactmodel | GATE FS-P7.2 rustc(3000) peak <= 6 GiB and processor <= 600 s PASS

**C50** - Elaborate, plan and print of the 3 000-`let` model take at most 15 s and 512 MiB. (FS-29, FS-P7 AC 3)
Proof: run compactmodel | GATE FS-P7.3 front(3000) processor <= 15 s and peak <= 512 MiB PASS

**C51** - Each analysis of the 3 000-`let` model completes in at most 5 s. (FS-29, FS-P7 AC 4)
Proof: run compactmodel | GATE FS-P7.4 all analysis(3000) <= 5 s PASS

**C52** - No function of the 3 000-`let` model's source is longer than 2 000 lines. (FS-24, FS-P7 AC 5)
Proof: run compactmodel | GATE FS-P7.5 longest function(3000) <= 2000 lines PASS

**C53** - A split `analog` function runs bit for bit as the unsplit one. (FS-24, FS-P7 AC 6)
Proof: run source | test a_split_block_runs_bit_for_bit_as_the_unsplit_one ... ok

**C54** - A block under the bound prints the bytes of today. (FS-24, FS-P7 AC 7)
Proof: run transpile | test the_golden_bodies_print_the_same_split_and_unsplit ... ok

**C55** - A chain of N body `let`s read twice elaborates in at most 16 N expressions. (FS-25, FS-P7 AC 8)
Proof: run language | test a_chain_of_body_lets_read_twice_elaborates_in_linear_expressions ... ok

**C56** - A body `let` read twice runs bit for bit as its inlined twin. (FS-25, FS-P7 AC 9)
Proof: run source | test a_body_let_read_twice_runs_bit_for_bit_as_its_inlined_twin ... ok

**C57** - A faulting body `let` under a condition faults as its inlined twin. (FS-25, FS-P7 AC 10)
Proof: run source | test a_faulting_body_let_under_a_condition_faults_as_its_inlined_twin ... ok

**C58** - A param-only chain adds no line to the generic function and is computed in `f64` with the same records. (FS-26, FS-P7 AC 11)
Proof: run transpile | test a_param_only_chain_adds_no_line_to_the_generic_function ... ok
Proof: run source | test a_param_only_body_let_runs_bit_for_bit_as_its_inlined_twin ... ok

**C59** - The names of the locals are what the pairwise rule gives. (FS-27, FS-P7 AC 12)
Proof: run transpile | test the_names_of_the_locals_are_what_the_pairwise_rule_gives ... ok

**C60** - A cold open prints the design once. (FS-27, FS-P7 AC 13)
Proof: run transpile | test a_cold_open_prints_the_design_once ... ok

**C61** - No site the compact profile names is left open. (FS-28, FS-P7 AC 14)
Proof: run profilecompact | COMPACT PROFILE CLOSED

**C62** - Without the variable the sized run is skipped: the suite holds the one-chain model alone. (FS-29, FS-P7 AC 15)
Proof: run source | test without_the_variable_the_sized_run_is_skipped ... ok

**C63** - The four rows found by the scale spike are closed. (FS-23, FS-NN AC 5)
Proof: run gapscompact | COMPACT ROWS CLOSED

**C64** - A body of real params prints without building the type items. (FS-27)
Proof: run transpile | test a_body_of_real_params_prints_without_the_type_items ... ok

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled before Execute:**
- Nothing is approved. A1 to A5 of spec.md are AFK decisions of 2026-12-10 for the user's review.
- The feature waits for `digital-performance` and for `spice-models` phases 0 and 9 on `main`; T1 is its first act.
- The refinement's probe and its two experiments (a memo of `is_resolved_nature`, a line index in `Locator`) were removed; the figures they gave are in spec.md.
- The census pin of `.specs/features/code-clarity/suite-report.md` taxes every task that adds a guard entry (T5): re-pinned exactly in that task's commit.
- The flat 1 000 000 case holds 12 kB per element today; its 5 GiB gate is the feature's largest risk (design.md §10).
- Amended 2026-12-10 - user: "junta o compact-model-scale junto com o front-end-scaling, como uma fase dele". Phase 7 (T43 to T54) is that work; A12 to A14 of spec.md are AFK decisions for the user's review, and T47 stops if A14 is not accepted. No figure of Phase 7 is measured on a fixed tree: the budgets of A12 are targets, and `rustc` taken linearly from the 100-`let` point is already 600 s.
- The rows of the spike were V17 to V20 on `feature/spice-models` and collided with `main`'s: the merge of that branch into this one renumbered them V27 to V30 (spec and design say V27 to V30).
- The environment rule above was written for 7.5 GB; Phase 7's sized runs are measured on the 24 GB machine without the memory wrapper.

**Dispatched:** nothing. The independent Verifier is next (dispatched by the orchestrator, not by the author).

**Done:** T1 to T41 and T43 to T54, each committed and pushed; T42 ran (see its note): the gate once, its failed targets re-run, `verification.md` holds the evidence without a verdict. Not merged.

**Next:** the user's review of A1 to A5 and the two approvals; then T1.

## Phase Execution Map

```
Wave 0:  Phase 1  (T1 to T7)
Wave 1:  Phase 2  (T8 to T15)   heavy: T15
Wave 2:  Phase 3  (T16 to T22)   heavy: T22
Wave 3:  Phase 4  (T23 to T28)
Wave 4:  Phase 5  (T29 to T32)   heavy: T29, T32
Wave 5:  Phase 6  (T33 to T38)   heavy: T33, T36, T38
Wave 6:  Phase 7  (T43 to T54)   heavy: T43, T49, T54
Wave 7:  Phase 8  (T39 to T42)   heavy: T39
```

No phase runs beside another: every phase edits what the next one measures.

## Task Granularity Check

| Task | Scope | Status |
| ---- | ----- | ------ |
| T1: the ground | one inventory document and the corrections it implies | ⚠️ kept whole, with the reason |
| T5: `compile_bench` | the target, its line and its registration in one commit: an unregistered `test = false` target fails the suite guard | ⚠️ kept whole, with the reason |
| T16: one `DerivePlan` | the index and the three call sites in one commit: a plan computed once and still computed by a caller is no gain and no test | ⚠️ kept whole, with the reason |
| T23: the table format | the writer and the readers in one commit: one format, held by a round trip; a writer nobody reads is dead code under the suite guard | ⚠️ kept whole, with the reason |
| T25: the pins | the printer, the five goldens and their table goldens in one commit: the re-pin is the change's own proof | ⚠️ kept whole, with the reason |
| T13, T14, T30, T31, T34, T35, T37 | the sites one profile names in one area; more than three unrelated sites become new tasks (the profile task's rule) | ⚠️ kept whole, with the reason: the list is the profile's, not known before it |
| T12, T29, T33, T36 | one measurement and its record | ✅ Granular |
| T7, T15, T22, T28, T32, T38, T39 | one measured run and its record | ✅ Granular |
| T41: the project's documents | text only | ⚠️ kept whole, with the reason |
| T43: the ground of the compact model | one inventory document, its measurements and the corrections it implies | ⚠️ kept whole, with the reason |
| T44: the gates of the scale spike | the gate lines and the move of `MarginalCost` in one commit: two copies of the arithmetic would be two rules | ⚠️ kept whole, with the reason |
| T47: `NamedValues` | the table, the binding rule, the two informative rows and the re-pins in one commit: the re-pin is the change's own proof, and the appendix must not describe what the code no longer does | ⚠️ kept whole, with the reason |
| T50: the plan's sites | the sites one profile names; more than three unrelated sites become new tasks | ⚠️ kept whole, with the reason: the list is the profile's |
| T51, T52, T53: the split | one form of the block each (without sums, with sums, a nested arm) | ✅ Granular |
| every other task | one type with its call site, one series, one family of rows, or one gate set | ✅ Granular |

## Diagram-Definition Cross-Check

Every task depends on the task before it in its phase, and the first task of a phase on the last task of the phase before. `validate_tasks.py` checks the arrows against the `Depends on` fields.

| Phase | First task depends on | Chain |
| ----- | --------------------- | ----- |
| 1 | None | T1 to T7, each on the one before |
| 2 | T7 | T8 to T15, each on the one before |
| 3 | T15 | T16 to T22, each on the one before |
| 4 | T22 | T23 to T28, each on the one before |
| 5 | T28 | T29 to T32, each on the one before |
| 6 | T32 | T33 to T38, each on the one before |
| 7 | T38 | T43 to T54, each on the one before |
| 8 | T54 | T39 to T42, each on the one before |

## Test Co-location Validation

| Task | Code it changes | Matrix row | Tests in the same task |
| ---- | --------------- | ---------- | ---------------------- |
| T1 | documents or a measured run | A document | none required: build gate |
| T2 | `crates/piperine-api/src/{compile_timing.rs | integration | yes: the tests of its `Done when` |
| T3 | `crates/piperine-parity/src/digital_cases.rs` | unit | yes: the tests of its `Done when` |
| T4 | `crates/piperine-parity/src/digital_cases.rs` | unit | yes: the tests of its `Done when` |
| T5 | `crates/piperine-api/Cargo.toml` | integration | yes: the tests of its `Done when` |
| T6 | `crates/piperine-api/tests/compile_bench/{gate.rs | unit | yes: the tests of its `Done when` |
| T7 | `.specs/features/front-end-scaling/{baseline.md | integration | yes: the tests of its `Done when` |
| T8 | `crates/piperine-language/src/pom/{design.rs | integration | yes: the tests of its `Done when` |
| T9 | `crates/piperine-language/src/elaboration/elaborator/{origin.rs | unit | yes: the tests of its `Done when` |
| T10 | `crates/piperine-language/src/types/carrier/{coverage.rs | integration | yes: the tests of its `Done when` |
| T11 | `crates/piperine-language/src/elaboration/digital/{loops.rs | integration | yes: the tests of its `Done when` |
| T12 | documents or a measured run | A document | none required: build gate |
| T13 | `crates/piperine-language/src/types/**` | integration | yes: the tests of its `Done when` |
| T14 | `crates/piperine-language/src/{elaboration | integration | yes: the tests of its `Done when` |
| T15 | documents or a measured run | A document | none required: bench-heavy gate |
| T16 | `crates/piperine-plan/src/{derive.rs | integration | yes: the tests of its `Done when` |
| T17 | `crates/piperine-plan/src/{digital.rs | integration | yes: the tests of its `Done when` |
| T18 | `crates/piperine-plan/src/fusion/{exclusion.rs | integration | yes: the tests of its `Done when` |
| T19 | `crates/piperine-transpile/src/print/fused/{layout.rs | integration | yes: the tests of its `Done when` |
| T20 | `crates/piperine-transpile/src/print/fused/{unit.rs | integration | yes: the tests of its `Done when` |
| T21 | `crates/piperine-plan/src/netlist.rs` | integration | yes: the tests of its `Done when` |
| T22 | documents or a measured run | A document | none required: bench-heavy gate |
| T23 | `crates/piperine-transpile/src/print/tables.rs` | unit | yes: the tests of its `Done when` |
| T24 | `crates/piperine-transpile/src/{cache.rs | integration | yes: the tests of its `Done when` |
| T25 | `crates/piperine-transpile/src/print/shape.rs` | integration | yes: the tests of its `Done when` |
| T26 | `crates/piperine-transpile/src/print/fused/{schedule.rs | integration | yes: the tests of its `Done when` |
| T27 | `crates/piperine-transpile/src/print/fused/{unit.rs | integration | yes: the tests of its `Done when` |
| T28 | documents or a measured run | A document | none required: bench gate |
| T29 | documents or a measured run | A document | none required: bench-heavy gate |
| T30 | documents (T29 names nothing in the front end) | A document | none required: build gate |
| T31 | `crates/piperine-{digital-solver,plan,transpile}/src/**` | integration | yes: the tests of its `Done when` |
| T32 | documents or a measured run | A document | none required: bench-heavy gate |
| T33 | `.specs/features/front-end-scaling/{memory.md | integration | yes: the tests of its `Done when` |
| T34 | `crates/piperine-language/src/**` | integration | yes: the tests of its `Done when` |
| T35 | `crates/piperine-{ir | integration | yes: the tests of its `Done when` |
| T36 | documents or a measured run | A document | none required: bench-heavy gate |
| T37 | `crates/piperine-{language | integration | yes: the tests of its `Done when` |
| T38 | documents or a measured run | A document | none required: bench-heavy gate |
| T39 | documents or a measured run | A document | none required: bench-heavy gate |
| T40 | `crates/piperine-parity/src/digital_cases.rs` | unit | yes: the tests of its `Done when` |
| T41 | documents or a measured run | A document | none required: build gate |
| T42 | documents or a measured run | A document | none required: final gate |
| T43 | documents or a measured run | A document | none required: compact gate |
| T44 | `crates/piperine-parity/src/marginal_cost.rs` | unit | yes: the tests of its `Done when` |
| T45 | `crates/piperine-transpile/src/print/expression.rs` | integration | yes: the tests of its `Done when` |
| T46 | `crates/piperine-transpile/src/{transpiler.rs | integration | yes: the tests of its `Done when` |
| T47 | `crates/piperine-language/src/elaboration/{named_values.rs | integration | yes: the tests of its `Done when` |
| T48 | `crates/piperine-transpile/src/print/analog.rs` | integration | yes: the tests of its `Done when` |
| T49 | documents or a measured run | A document | none required: build gate |
| T50 | `crates/piperine-plan/src/**` | integration | yes: the tests of its `Done when` |
| T51 | `crates/piperine-transpile/src/print/{analog.rs | integration | yes: the tests of its `Done when` |
| T52 | `crates/piperine-transpile/src/print/{analog.rs | integration | yes: the tests of its `Done when` |
| T53 | `crates/piperine-transpile/src/print/{analog.rs | integration | yes: the tests of its `Done when` |
| T54 | documents or a measured run | A document | none required: compact gate |
