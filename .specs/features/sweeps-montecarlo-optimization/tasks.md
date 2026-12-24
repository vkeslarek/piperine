# Sweeps, Monte Carlo and Optimization Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/sweeps-montecarlo-optimization/design.md`
**Spec**: `.specs/features/sweeps-montecarlo-optimization/spec.md`
**Status**: Draft (2026-12-22). Written on the recommendations of U1 to U4 of spec.md; the tasks an answer would change say so.
**Approved**: [written when the user approves - YYYY-MM-DD - user: "their words"]
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run api-host**: `cargo test -p piperine-api --test host`
**Run api-lib**: `cargo test -p piperine-api --lib`
**Run api-memory**: `cargo test -p piperine-api --test memory`
**Run api-session**: `cargo test -p piperine-api --test session`
**Run book**: `cargo test -p piperine --test book host::`
**Run cli-commands**: `cargo test -p piperine-cli --test commands`
**Run guards-documentation**: `cargo test -p piperine-repository-guards --test documentation`
**Run guards-naming**: `cargo test -p piperine-repository-guards --test naming`
**Run parity-host**: `cargo test -p piperine-parity --test source_host`
**Run py**: `rm -f /var/tmp/piperine-sweeps-wheels/*.whl && /var/tmp/piperine-python-venv/bin/maturin build --manifest-path /home/keslarek/Git/piperine-sweeps/crates/piperine-python/Cargo.toml --features python -o /var/tmp/piperine-sweeps-wheels && /var/tmp/piperine-python-venv/bin/pip install --force-reinstall --no-deps /var/tmp/piperine-sweeps-wheels/*.whl && cd /var/tmp && /var/tmp/piperine-python-venv/bin/pytest -v -p no:cacheprovider --ignore=/home/keslarek/Git/piperine-sweeps/crates/piperine-python/tests/test_setup.py /home/keslarek/Git/piperine-sweeps/crates/piperine-python/tests`

**59 tasks in five phases** (0 to 4): phase 0, the host core (12 tasks: three parallel lanes, a merge point, one lane, a verification); phase 1, the contract (9 tasks, one lane, a verification); phase 2, nine parallel lanes (28 tasks); phase 3, the merge and build (1 task); phase 4, verification, two reviews and the gate (9 tasks). 63 checks, one per acceptance criterion and edge case of spec.md.

**Starts** after `spec-closure` and `spice-models` are merged. **Order with `host-analyses`** (its design, "Shared with the sibling", agrees): this feature's phase 0, this feature's phase 1 (head announced by T21), then `host-analyses` phase 1 from that head, then every lane of both features at once. The three contract phases edit `session.rs`, the request module and `cli.rs`, so they never run at once. This feature's phase 2 lanes branch from the head that has `host-analyses` phase 1, because T22 reads its `RunOutcome`; if that phase is late, every lane but `A engine`, `F cli` and `G python` can open from T21's head.

**Executors (user rule).** Sonnet implements every task unless the task names another executor; **Opus verifies**. After **three failed verifications of the same work**, the next fixes of that work are made by **Opus**. An author never verifies their own work. There is no Fable phase: the reviews end with Opus (T55, T56).

**Lanes (batch, then build).** A lane writes its whole batch **without running cargo**, one commit per task, in its own worktree (`~/Git/piperine-sweeps-<lane>`, branch `sweeps/<lane>`) from the head named for it. A merge task then merges the lanes, builds once and gates everything (T6, T50); verifiers and fix rounds come after. Two lanes never edit the same file. The exceptions are the single lanes of phase 0b and phase 1: each is its own build lane and gates every task as it goes, because the lanes after it stand on what it builds.

Rules every task follows (repeated so a worker needs no other file):

- **Environment** (tasks that run cargo). In the same command: `CARGO_TARGET_DIR=/var/tmp/piperine-target-sweeps TMPDIR=/var/tmp/piperine-tmp-sweeps PIPERINE_CACHE_DIR=/var/tmp/piperine-cache-sweeps CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, under `nice` and `systemd-run --user --scope --quiet -p CPUQuota=300%`; a heavy run (`cargo test --workspace`, the memory target) also under `-p MemoryMax=14G -p MemorySwapMax=0`. At most three lanes run cargo at once. If `df /home` or `df /var/tmp` passes 90 %, stop and report.
- Never `git stash`, never `git reset --hard`, never `git checkout -- .`, never a forced push, never `cargo clean`, never `pkill`; stop only a process the task started, by its id, and never a parent process.
- **A lane task has no cargo**: it is done when its code and its tests are written to the signatures of design.md and committed. Its tests are judged at the merge point. A lane that needs a signature the design does not give stops and asks; it does not invent one in another lane's file.
- **Tests come from the criterion.** Each test asserts the value its check states; the pinned bits come from `reference/draws.py` and `reference/nelder_mead.py` (run with `python3 -B`), never from the implementation's own output.
- **No tolerance is written in a test.** A numeric bound is a constant of `ToleranceContract`; T20 adds the one this feature needs.
- **Code rules (CLAUDE.md).** No free function (tests included: helpers are methods of a test type), no macro, full-word names, a doc comment on every item, no `unwrap` or `expect` on a user path, no `unsafe` outside `piperine-abi`'s `raw`, `thunk.rs`, `caller.rs`, no `#[allow]`, no new test target.
- **Fail loud.** A form not supported is refused by name with `P0010`; nothing is skipped silently.
- **Gate policy.** Per task with cargo: the `**Build**` line and its `Gate`. The full gate runs once, at T57. No other feature's proofs are run.
- **Commits.** One task, one commit, conventional type, the trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`, checked with `check_commit.py` before it is made. `tasks.md` is marked in the task's commit for the build lanes and at the merge point for the phase 2 lanes (so that lanes do not collide on this file).
- **Also edits.** `Where` names the file the task is about; `Also edits` lists every other file it may touch. A file in neither is another task's.

---

## Test Coverage Matrix

> Generated from the codebase, the project guidelines and the spec. Guidelines found: `CLAUDE.md` (Build and test, Tests, Code rules), `crates/piperine-repository-guards/data/target_plan.tsv` (no new target), `crates/piperine-parity/src/contract.rs` (`ToleranceContract`), `crates/piperine-python/tests/host_surface.tsv` (MD-88).

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| --- | --- | --- | --- | --- |
| Host core (`piperine-api`: `compiled_design`, `run_sink`, `cancel`, `host_value`) | integration | 1:1 to the criteria of SMO-17 to SMO-20; threads; the refusals | `crates/piperine-api/tests/session/*.rs` | `Run api-session` |
| Batch rules, pure (`axis`, `generator`, `vary`, `search`, `sweep` table, `optimize` combine) | unit | exact values from the oracle scripts; every refusal | `crates/piperine-api/src/batch/*.rs` (`mod tests`) | `Run api-lib` |
| Batch rules on a design (`runner`, `monte_carlo`, `optimize`, `request`, `batch_keys`) | integration | 1:1 to the criteria and every edge case; one thread against eight | `crates/piperine-api/tests/host/batch_*.rs` | `Run api-host` |
| Memory | integration under `HeapCounter` | the bound of SMO-07 | `crates/piperine-api/tests/memory/batch.rs` | `Run api-memory` |
| Numeric results | integration against a closed form | every statistic and optimum, bounds from `ToleranceContract` | `crates/piperine-parity/tests/source_host/batches.rs` | `Run parity-host` |
| Solver (`sink` lifetime, cancel flag) | integration | no behaviour change; the flag's step | `crates/piperine-solver/tests/{protocol,transient}/*.rs` | `cargo test -p piperine-solver` |
| ABI and transpile thread marks | integration (compile-time assertions) | `Send`/`Sync` of each type named | `crates/piperine-abi/tests/contract/`, `crates/piperine-transpile/tests/compile/` | `Run abi-contract`; `cargo test -p piperine-transpile --test compile` |
| Command line | integration on the binary | each flag, each printed line, each exit code | `crates/piperine-cli/tests/commands/{batches,usage}.rs`; unit in `render/batch.rs` | `Run cli-commands` |
| Python host | pytest on the installed wheel | every method, each exception, the ledger | `crates/piperine-python/tests/test_*.py` | `Run py` |
| Documents | guard and Book tests | each listing runs; the ledgers say what the spec asks | `tests/book/host.rs`, `crates/piperine-repository-guards/tests/{naming.rs,documentation/batches.rs}` | `Run book`; `Run guards-documentation`; `Run guards-naming` |
| Types only (`batch.rs`), fixtures | none of their own | build gate; the fixtures are pinned by T19 | - | build gate |

## Gate Check Commands

> Generated from the codebase (CLAUDE.md, "Build and test").

| Gate Level | When to Use | Command |
| --- | --- | --- |
| Quick | a task of a build lane with unit tests | `**Build**`; `Run api-lib` |
| Full | a task of a build lane with integration tests, and each merge point | `**Build**`; the `Run` lines its `Gate` names; `cargo test -p <crate>` for each crate touched |
| Build | types-only tasks | `**Build**` |
| Feature | once, T57 | the three stages of CLAUDE.md's gate policy, then `Run py` and `check_proofs.py` |

---

## Execution Plan

Phases run in order. Inside phase 0a and phase 2 the lanes run at once; inside a lane the tasks run in order. The diagrams list each dependency inside a phase.

### Phase 0a: the host core, three lanes (no cargo), then the merge

Lanes: `names` (T1), `solver` (T2, T3), `threads` (T4, T5); merge and build: T6.

```
T2 -> T3
T4 -> T5
T1 -> T6
T3 -> T6
T5 -> T6
```

### Phase 0b: the host core, one build lane

One lane (`core`), cargo per task; T12 verifies phase 0 (Opus).

```
T6 -> T7
T7 -> T8
T8 -> T9
T9 -> T10
T10 -> T11
T11 -> T12
```

### Phase 1: the contract, one build lane

One lane (`contract`), cargo per task; T21 verifies it (Opus) before the lanes open.

```
T13 -> T14
T13 -> T15
T14 -> T16
T14 -> T17
T17 -> T18
T18 -> T19
T16 -> T21
T19 -> T21
T20 -> T21
T15 -> T21
```

### Phase 2: nine lanes (no cargo)

Each lane branches from the head that has T21 and `host-analyses` phase 1, and writes only the files of its row. `G python` and `I documents` share no file: `test_book.py` is I's, every other Python file is G's.

| Lane | Tasks | Files it owns |
| --- | --- | --- |
| A engine | T22, T23, T24 | `crates/piperine-api/src/batch/{point,design_cache,runner}.rs`, `crates/piperine-api/tests/host/batch_engine.rs` |
| B sweeps | T25, T26 | `crates/piperine-api/src/batch/{axis,sweep}.rs`, `crates/piperine-api/tests/host/batch_sweep.rs` |
| C draws | T27 to T30 | `crates/piperine-api/src/batch/{generator,vary,monte_carlo}.rs`, `crates/piperine-api/tests/host/batch_monte_carlo.rs`, `crates/piperine-api/tests/memory/batch.rs` |
| D search | T31 to T34 | `crates/piperine-api/src/batch/{bounds,search,optimize}.rs`, `crates/piperine-api/tests/host/batch_optimize.rs` |
| E keys | T35, T36, T37 | `crates/piperine-api/src/request/batch_keys.rs`, `crates/piperine-api/src/batch/request.rs`, `crates/piperine-api/src/request.rs`, `request/run_table.rs`, `request/rules.rs`, `crates/piperine-api/tests/host/batch_keys.rs` |
| F cli | T38 to T41 | `crates/piperine-cli/src/cli.rs`, `src/commands/{batch,run,test}.rs`, `src/render/batch.rs` and the two `mod` lists, `tests/commands/{batches,usage}.rs`, `tests/projects/batches/` |
| G python | T42, T43, T44 | `crates/piperine-python/src/{batch,lib,request}.rs`, `python/piperine/{batch,__init__,project}.py`, `_piperine.pyi`, `tests/{test_batches,test_request_keys}.py`, `tests/{host_surface,api_cases}.tsv` |
| H oracles | T45, T46 | `crates/piperine-parity/tests/source_host/batches.rs` |
| I documents | T47, T48, T49 | `docs/spec/{part_viii_host,appendix_c_implementation}.md`, `GAPS.md`, `ROADMAP.md`, `.specs/STATE.md`, `docs/book/content.html`, `tests/book/{host.rs,inventory.tsv}`, `crates/piperine-repository-guards/tests/documentation/batches.rs`, `crates/piperine-python/tests/test_book.py` |

```
T22 -> T23
T23 -> T24
T25 -> T26
T27 -> T28
T28 -> T29
T29 -> T30
T31 -> T33
T32 -> T33
T33 -> T34
T35 -> T36
T36 -> T37
T39 -> T40
T38 -> T41
T40 -> T41
T42 -> T43
T43 -> T44
T45 -> T46
T47 -> T48
```

### Phase 3: merge and build

One lane (`merge`).

```
(no dependency inside the phase)
```

### Phase 4: verification, reviews and the gate

Four verifiers at once (T51 to T54), then the two reviews in order, then the gate.

```
T51 -> T55
T52 -> T55
T53 -> T55
T54 -> T55
T55 -> T56
T56 -> T57
T57 -> T58
T58 -> T59
```

---

## Task Breakdown

### Phase 0a: the host core, three lanes (no cargo), then the merge

#### T1: The host's names lose the `Api` prefix

**What**: Rename `ApiProject` to `Project`, `ApiVerdict` to `Verdict`, `ApiRecordField` to `RecordField` and `ApiHeld` to `Held` in every crate, test, Book listing and ledger row; files keep their names; nothing else is renamed.
**Where**: `crates/piperine-api/src/lib.rs`
**Also edits**: every file the `rg` line lists; `crates/piperine-repository-guards/tests/naming.rs` (the test)
**Depends on**: None
**Requirement**: SMO-20
**Lane**: names
**Executor**: Sonnet

**Done when**:

- [ ] C1 (SMO-20, The host core AC 1): `smo20_ac1_no_public_item_of_the_host_keeps_the_api_prefix` passes (`guards-naming`)
- [ ] Every file `rg -l 'ApiProject|ApiVerdict|ApiRecordField|ApiHeld'` lists is edited (about 110: `crates/piperine-{api,cli,parity,python}`, `src/`, `tests/book`, `tests/integrated`, `docs/book/content.html`, `docs/pom`, `crates/piperine-python/tests/host_surface.tsv`, `README.md`); the same command then lists only `.specs/` and `GAPS.md` history
- [ ] A local or a field named after the old type (`api_project`) is renamed with it; `RecordSink` is left for T7
- [ ] The new guard test scans `crates/piperine-api/src` with the shared source scan and fails on any `pub` `struct`, `enum`, `trait` or `type` whose name starts with `Api`

**Tests**: guard: `crates/piperine-repository-guards/tests/naming.rs`
**Gate**: none in the lane (no cargo); gated at T6
**Commit**: `refactor(api): the host's types drop the api prefix`

---

#### T2: The solver's sink may borrow

**What**: Give the solver's sink box a lifetime: `Solver<'s>`, `Protocol<'s, D, A>`, `SinkDelivery<'s>`, `HostHooks<'s>`, `with_sink(self, sink: Box<dyn Sink + 's>)`, `set_sink(&mut self, sink: Box<dyn Sink + 's>)`; no behaviour changes and the step observer keeps its `'static` box.
**Where**: `crates/piperine-solver/src/protocol/sink.rs`
**Also edits**: `crates/piperine-solver/src/protocol/*.rs` that name `Protocol<`, `src/analyses/solver.rs`, `src/analyses/adapters.rs`, and the tests that name those types
**Depends on**: None
**Requirement**: SMO-18
**Lane**: solver
**Executor**: Sonnet

**Done when**:

- [ ] Every `Protocol<` (15 sites in 9 files) and every `HostHooks` (6 files) carries the lifetime; no `unsafe`, no `transmute`, no `'static` bound added anywhere
- [ ] `protocol_sink::smo18_a_sink_that_borrows_a_local_receives_each_record`: a sink holding `&mut Vec<_>` of a local, boxed and given to `with_sink`, leaves in that `Vec` the records the owning sink of the file's first test collects, in the same order; the `Vec` is read after the solver is dropped
- [ ] If the lifetime cannot reach the sink without `unsafe` or a `'static` bound, stop and report (design, Risks, first row); do not fall back to a queue

**Tests**: integration: `crates/piperine-solver/tests/protocol/protocol_sink.rs`
**Gate**: none in the lane (no cargo); gated at T6
**Commit**: `refactor(solver): the sink box carries a lifetime`

---

#### T3: A transient stops at a flag

**What**: `TransientAnalysisOptions::with_cancel(self, flag: Arc<AtomicBool>) -> Self`; the transient reads the flag after each accepted step and ends with a new variant `Cancelled` of the error its `solve` returns.
**Where**: `crates/piperine-solver/src/analyses/transient/options.rs`
**Also edits**: the transient loop that owns the accepted-step sequence; `crates/piperine-solver/tests/transient/main.rs` (`mod cancel;`)
**Depends on**: T2
**Requirement**: SMO-19
**Lane**: solver
**Executor**: Sonnet

**Done when**:

- [ ] The flag is read once per accepted step with `Ordering::Relaxed`, never inside Newton; with no flag the transient reads nothing
- [ ] `cancel::smo19_a_flag_set_at_the_third_step_ends_the_run_there`: a step observer sets the flag in its third call; the run returns the `Cancelled` variant and the observer was called exactly 3 times
- [ ] `cancel::smo19_a_flag_never_set_changes_no_step`: the accepted-step count and the last solution of a run with an unset flag equal those of the run without one, bit for bit

**Tests**: integration: `crates/piperine-solver/tests/transient/cancel.rs`
**Gate**: none in the lane (no cargo); gated at T6
**Commit**: `feat(solver): a transient stops at a cancel flag`

---

#### T4: A library and a device type are `Sync`

**What**: `unsafe impl Sync for RawLibrary` and `for RawDeviceType`, each with a `// SAFETY:` comment that cites ABI §12.4 (a shape, a library and a device type are immutable and may be read from any thread).
**Where**: `crates/piperine-abi/src/raw/library.rs`
**Depends on**: None
**Requirement**: SMO-17
**Lane**: threads
**Executor**: Sonnet

**Done when**:

- [ ] The two `unsafe impl` are in `raw/`, the place `unsafe` is allowed; none is added elsewhere
- [ ] `contract::smo17_a_library_and_a_device_type_are_sync`: a method `ThreadMarks::sync::<T: Sync>()` of a test type is called for both types (a compile-time assertion; no free function)

**Tests**: integration: `crates/piperine-abi/tests/contract/contract.rs`
**Gate**: none in the lane (no cargo); gated at T6
**Commit**: `feat(abi): a library and a device type are sync`

---

#### T5: A compiled design crosses threads

**What**: `Compiled` is `Send + Sync`: any `Rc` or `RefCell` among its fields (`FusionPlan`, `DerivePlan`, `CacheEntry`, `Loaded`, `DeriveExport`) becomes `Arc` or an immutable value; no `unsafe` in this crate.
**Where**: `crates/piperine-transpile/src/compiled.rs`
**Also edits**: the file of any field type that needs `Arc`
**Depends on**: T4
**Requirement**: SMO-17
**Lane**: threads
**Executor**: Sonnet

**Done when**:

- [ ] `compiled::smo17_a_compiled_design_is_send_and_sync`: the compile-time assertion, as a method of a test type
- [ ] `compiled::smo17_two_threads_instantiate_one_compiled_design`: two scoped threads each call `circuit()` on one `&Compiled` of the target's RC fixture and both get `Ok`
- [ ] `Settings` is asserted `Send + Sync + Clone` in the same test

**Tests**: integration: `crates/piperine-transpile/tests/compile/compiled.rs`
**Gate**: none in the lane (no cargo); gated at T6
**Commit**: `feat(transpile): a compiled design is send and sync`

---

#### T6: Merge point 0a: build and gate

**What**: Merge the lanes `names`, `solver` and `threads` into the feature branch, build, and fix until the gate is green; each fix is its own commit naming the task it repairs.
**Where**: `.specs/features/sweeps-montecarlo-optimization/tasks.md`
**Depends on**: T1, T3, T5
**Requirement**: SMO-17, SMO-18, SMO-19, SMO-20
**Lane**: merge
**Executor**: Sonnet

**Done when**:

- [ ] `**Build**` is green with zero warnings
- [ ] `cargo test -p piperine-abi -p piperine-solver -p piperine-transpile -p piperine-api -p piperine-cli -p piperine-repository-guards` and `cargo test -p piperine --test book` pass; no assertion was weakened and no test removed
- [ ] C1 (SMO-20, The host core AC 1) passes (`guards-naming`)
- [ ] T1 to T5 are marked done here with their commit hashes

**Tests**: the targets of the three lanes
**Gate**: Build; Run guards-naming; the `cargo test -p` line above
**Commit**: `docs(specs): merge point 0a of the sweeps host core`

---

### Phase 0b: the host core, one build lane

#### T7: `RunSink`, lent for one call

**What**: Add `RunSink` (`fn record(&mut self, record: &Record) {}`) and `Unobserved`; `Session::run(&mut self, sink: &mut dyn RunSink)`; remove `RecordSink` and every `Rc<RefCell<dyn RecordSink>>`; `RecordDelivery<'s>` and `RecordFile<'s>` hold `&'s mut dyn RunSink`; `Verdict` implements `RunSink`.
**Where**: `crates/piperine-api/src/run_sink.rs`
**Also edits**: `crates/piperine-api/src/record.rs`, `session.rs`, `session/*.rs`, `verdict.rs`, `lib.rs`, `crates/piperine-api/tests/session/main.rs` (`mod run_sink;`), and every caller above
**Depends on**: T6
**Requirement**: SMO-18
**Lane**: core
**Executor**: Sonnet

**Done when**:

- [ ] C7 (SMO-18, The host core AC 7): `run_sink::smo18_ac7_a_borrowed_sink_sees_each_record_in_order` passes (`api-session`)
- [ ] Design, "RunSink": the signatures are exactly those
- [ ] Every caller is converted: `crates/piperine-cli`, `crates/piperine-python/src`, `crates/piperine-parity/src/sinks.rs` and its users, `tests/book`, `tests/integrated`, `src/`, the Book's Rust listings in `docs/book/content.html` (about 80 files hold `Rc::new(RefCell::new(`; only those that wrap a sink change)
- [ ] `rg 'RecordSink' crates src tests docs/book` lists nothing
- [ ] No record is delivered later than today: `records` and `analyses` pass with their assertions unchanged

**Tests**: integration: `crates/piperine-api/tests/session/run_sink.rs`
**Gate**: Build; Run api-session; `cargo test -p piperine-api -p piperine-cli -p piperine-parity`; Run book
**Commit**: `refactor(api): a run borrows its sink for one call`

---

#### T8: `HostValue`

**What**: Add `HostValue { Real(f64), Integer(i128), Bool(bool), Text(String), Pattern(String) }` with `shown()` and `cell()`, and `Session::set_value(&mut self, path: &str, value: &HostValue)` (`pub(crate)`): a real as `set_at(path, v, 0.0)`, any other as `set_text`.
**Where**: `crates/piperine-api/src/host_value.rs`
**Depends on**: T7
**Requirement**: SMO-17
**Lane**: core
**Executor**: Sonnet

**Done when**:

- [ ] Unit tests in the file: `shown()` of `Real(1000.0)`, `Integer(-3)`, `Bool(true)`, `Text("Fast")`, `Pattern("10xz")` is `1000`, `-3`, `true`, `Fast`, `10xz` (a real by `RenderNumber`)
- [ ] `host_values::smo17_a_value_is_written_as_its_kind`: on `bounded_params.msl`, `set_value` of a real inside the `where` is read back from `params()`, and one outside is `E0802`

**Tests**: unit in the file; integration: `crates/piperine-api/tests/session/deferred_where.rs`
**Gate**: Build; Run api-session; Run api-lib
**Commit**: `feat(api): a host value of any kind`

---

#### T9: `CancelToken` and the three failures

**What**: Add `CancelToken`; `RequestOptions::cancel: Option<CancelToken>` (a host field: no run key, no flag); `Failure::Cancelled`, `Failure::Structure { values, cause: Arc<Failure> }`, `Failure::Infeasible { constraint, margin, values }`; the transient is given the token's flag (T3) and its `Cancelled` becomes `Failure::Cancelled`.
**Where**: `crates/piperine-api/src/cancel.rs`
**Also edits**: `crates/piperine-api/src/failure.rs`, `request/options.rs`, `session/transient.rs`, `lib.rs`, `crates/piperine-api/tests/session/main.rs` (`mod cancel;`)
**Depends on**: T8
**Requirement**: SMO-19
**Lane**: core
**Executor**: Sonnet

**Done when**:

- [ ] C8 (SMO-19, The host core AC 8): `cancel::smo19_ac8_a_cancelled_transient_ends_between_two_steps` passes (`api-session`)
- [ ] Design, "CancelToken": the signatures are exactly those; `Failure::Cancelled` has no code and the stage `cancelled`; `Structure` reports its cause's stage and text after a line naming `values`
- [ ] `cancel::smo19_send_marks`: `Failure`, `Table`, `Record`, `RunSpec`, `Project` are `Send` (compile-time, methods of a test type). If `Failure` is not `Send` because `Diagnostics` holds a `Design`, report it at the merge point and assert instead the failure a worker returns; do not add `unsafe`
- [ ] The test for C8 uses a fixture of `crates/piperine-api/tests/records/` that writes at least 10 records in a transient; the token is cancelled by the sink at its first record

**Tests**: integration: `crates/piperine-api/tests/session/cancel.rs`
**Gate**: Build; Run api-session
**Commit**: `feat(api): a token that cancels a run`

---

#### T10: `CompiledDesign`

**What**: Add `CompiledDesign` (`build`, `build_announced`, `session`, `variant`, `top`, `built`, `compile_timing`) and `DesignStructure`; split `Session::open_announced` at `bind` so that `Session::open` is `build` then `session`; `Session` holds the design in place of `compiled` and `ir`; `Project` derives `Clone`.
**Where**: `crates/piperine-api/src/compiled_design.rs`
**Also edits**: `crates/piperine-api/src/session.rs`, `project.rs`, `lib.rs`, `crates/piperine-api/tests/session/main.rs` (`mod compiled_design;`)
**Depends on**: T9
**Requirement**: SMO-17
**Lane**: core
**Executor**: Sonnet

**Done when**:

- [ ] C2 (SMO-17, The host core AC 2): `compiled_design::smo17_ac2_a_built_design_is_send_and_sync` passes (`api-session`)
- [ ] C3 (SMO-17, The host core AC 3): `compiled_design::smo17_ac3_a_second_session_calls_no_rustc` passes (`api-session`)
- [ ] C4 (SMO-17, The host core AC 4): `compiled_design::smo17_ac4_eight_sessions_on_eight_threads_give_the_table_of_one` passes (`api-session`)
- [ ] C5 (SMO-17, The host core AC 5): `compiled_design::smo17_ac5_another_top_print_or_structure_is_p0010` passes (`api-session`)
- [ ] C6 (SMO-17, The host core AC 6): `compiled_design::smo17_ac6_open_is_build_then_session` passes (`api-session`)
- [ ] Design, "CompiledDesign": the signatures are exactly those; `Session` stays not `Send`
- [ ] `session` builds only what is per run: the bound circuit, the param table, the probes' readers, the streams, the context
- [ ] The cache directory of each test is a fresh directory under `TMPDIR` given through `Settings`; an entry is counted as `crates/piperine-transpile/tests/compile/cache.rs` counts one
- [ ] The eight threads of C4 each call `design.session(&spec)` and `run` inside `std::thread::scope`; tables are compared cell by cell, reals by `to_bits`

**Tests**: integration: `crates/piperine-api/tests/session/compiled_design.rs`
**Gate**: Build; Run api-session; `cargo test -p piperine-api`
**Commit**: `feat(api): a design compiled once opens many sessions`

---

#### T11: Python follows the host core

**What**: The Python host takes phase 0: `Project.compile(run=None, **overrides) -> CompiledDesign` with `CompiledDesign.session(**overrides)`; `piperine.CancelToken` (`cancel()`, `cancelled`); the exceptions `CancelledError`, `StructureError`, `InfeasibleError` under `Failure`; the rows of `host_surface.tsv` and `api_cases.tsv` for every item of T7 to T10.
**Where**: `crates/piperine-python/tests/host_surface.tsv`
**Also edits**: `crates/piperine-python/src/{project.rs,session.rs,failure.rs,lib.rs}`, `python/piperine/{__init__.py,project.py,errors.py,_piperine.pyi}`, `tests/api_cases.tsv`, `tests/test_errors.py`, `tests/test_session.py`
**Depends on**: T10
**Requirement**: SMO-20
**Lane**: core
**Executor**: Sonnet

**Done when**:

- [ ] C10 (SMO-20, The host core AC 10): `test_host_surface.py::test_the_checked_in_table_covers_the_installed_host_surface` passes (`py`)
- [ ] Each of `CompiledDesign`, `CancelToken`, `HostValue`, `RunSink`, `Unobserved`, the three `Failure` variants and `RequestOptions::cancel` has a row: bound, or an exception with its reason (`RunSink`, `Unobserved`: Python sinks are the callables of `python-host`; `HostValue`: a Python value)
- [ ] `test_errors.py` gains one case per new exception; `test_session.py` gains `test_a_compiled_design_opens_two_sessions` (two sessions, equal tables)

**Tests**: pytest: `crates/piperine-python/tests/test_host_surface.py`
**Gate**: Build; Run py
**Commit**: `feat(python): the compiled design and the cancel token`

---

#### T12: Verify the host core

**What**: An Opus verifier that wrote none of T1 to T11 judges SMO-17 to SMO-20 at the head of phase 0: each of C1 to C8 and C10 against its criterion, the diff against `main` for a behaviour change (records order, timing of delivery, any output of `piperine run`), and the shapes against host document B1, B2.1 and B7 so that `host-iii` adds and never rewrites.
**Where**: `.specs/features/sweeps-montecarlo-optimization/verification.md`
**Depends on**: T11
**Requirement**: SMO-17, SMO-18, SMO-19, SMO-20
**Lane**: verify
**Executor**: Opus

**Done when**:

- [ ] A section `Phase 0` with one row per check (holds / does not hold, with the example tried) and a list of findings
- [ ] Every finding is closed by a commit of the phase 0 lane (Sonnet; Opus after three failed rounds on the same work) and re-judged
- [ ] The head is announced as the base `host-analyses` branches from

**Tests**: review: reruns `api-session`, `guards-naming`, `py`
**Gate**: Build; Run api-session; Run guards-naming; Run py
**Commit**: `docs(specs): verify the sweeps host core`

---

### Phase 1: the contract, one build lane

#### T13: The batch types

**What**: Declare every type of design, "The batch types", with its doc comment and derives (`Debug`, `Clone`, `PartialEq` where every field has it), re-export them from `lib.rs`, and create each lane file of `batch/` holding its `//!` header alone.
**Where**: `crates/piperine-api/src/batch.rs`
**Also edits**: `crates/piperine-api/src/lib.rs`; the twelve new files `crates/piperine-api/src/batch/*.rs`
**Depends on**: T12
**Requirement**: SMO-01, SMO-04, SMO-09
**Lane**: contract
**Executor**: Sonnet

**Done when**:

- [ ] `batch.rs` declares `mod point; mod design_cache; mod runner; mod axis; mod sweep; mod generator; mod vary; mod monte_carlo; mod bounds; mod search; mod optimize; mod request;` and the types; it holds no `impl` with behaviour except `Default` for `BatchOptions`, `Combine` (`WorstMargin`), `Method` (`NelderMead`), `Objective` (`Targets`)
- [ ] The `pub(crate)` types of the lanes (`BatchPoint`, `PointRun`, `PointOutcome`, `DesignCache`, `BatchRunner`, `SweepGrid`, `DrawGenerator`, `DrawTarget`, `VaryTargets`, `WhereBox`, `CandidateRank`, `SearchEnd`, `SimplexSearch`) are NOT declared here: each lane declares its own in its file, with the fields the design gives
- [ ] No method of the design is written as a stub: a signature with no body does not exist until its lane lands
- [ ] `PointResult { pub table: Table }` is declared here with the one field that exists today; T22 adds `pub outcome: RunOutcome` once `host-analyses` phase 1 has created that type, so `BatchSink::point` is never rewritten

**Tests**: unit in the file: the four defaults
**Gate**: Build; Run api-lib
**Commit**: `feat(api): the types of a batch`

---

#### T14: The batch fields of a request

**What**: `RunSpec` gains `sweep: Option<Sweep>`, `monte_carlo: Option<MonteCarlo>`, `optimize: Option<Optimize>`, `jobs: Option<usize>` (all `None` from the run table until T35), with `RunSpec::with_values` and `RunSpec::point`.
**Where**: `crates/piperine-api/src/request.rs`
**Depends on**: T13
**Requirement**: SMO-01
**Lane**: contract
**Executor**: Sonnet

**Done when**:

- [ ] `with_values` adds a `HostValue::Real` to `params` and any other to `param_texts` by its `shown()` text, replacing an entry of the same path, and validates as `Project::request` does
- [ ] `point()` is the request with the four fields `None` and everything else equal
- [ ] Unit tests in the file: `with_values([("r1.r", Real(2e3)), ("sections", Integer(3))])` gives `params == [("r1.r", 2000.0)]` and `param_texts == [("sections", "3")]`; a second call with `r1.r = 4e3` leaves one entry of 4000; `point()` of a request with a sweep has `sweep == None`
- [ ] `RUN_KEYS` is not edited here: until T35 a run table that writes `sweeps` is refused as an unknown key, as today

**Tests**: unit in the file
**Gate**: Build; Run api-lib
**Commit**: `feat(api): a request carries its batch`

---

#### T15: The verdict of each `require`

**What**: `Verdict::requires(&self) -> &[(String, bool)]`: one entry per `require` name in the order of its first record, `false` once any record of the name fails.
**Where**: `crates/piperine-api/src/verdict.rs`
**Depends on**: T13
**Requirement**: SMO-08
**Lane**: contract
**Executor**: Sonnet

**Done when**:

- [ ] Read by the record's `kind` field as `spec-closure` T404 leaves it; a `cover` and a `target` add no entry
- [ ] Unit tests in the file: records `require a pass`, `require b fail`, `require a fail`, `target t` give `[("a", false), ("b", false)]`; `require a pass` twice gives `[("a", true)]`

**Tests**: unit in the file
**Gate**: Build; Run api-lib
**Commit**: `feat(api): a verdict lists each require`

---

#### T16: The batch flags of a request

**What**: `RequestOverrides` gains `sweeps: Vec<String>`, `mc: Option<String>`, `vary: Vec<String>`, `jobs: Option<usize>`, each empty by default and carried by `Keys::with`; nothing reads them until T36.
**Where**: `crates/piperine-api/src/request/overrides.rs`
**Depends on**: T14
**Requirement**: SMO-02
**Lane**: contract
**Executor**: Sonnet

**Done when**:

- [ ] The four fields have doc comments giving the flag's text form (design, "Request keys")
- [ ] Unit test in the file: the default overrides have the four fields empty and leave a request unchanged
- [ ] This field is unread on the feature branch until merge point 3; it never reaches `main` unread

**Tests**: unit in the file
**Gate**: Build; Run api-lib
**Commit**: `feat(api): the batch flags of a request`

---

#### T17: A session refuses a batch request

**What**: `Session::run` on a request whose `sweep`, `monte_carlo` or `optimize` is `Some` returns `P0010`: "this run is a batch (`<key>`): run it with `Batch::run`".
**Where**: `crates/piperine-api/src/session.rs`
**Also edits**: `crates/piperine-api/tests/host/main.rs` (`mod batch_contract;`)
**Depends on**: T14
**Requirement**: SMO-01
**Lane**: contract
**Executor**: Sonnet

**Done when**:

- [ ] `batch_contract::smo01_a_session_refuses_a_request_with_a_batch`: a request of `examples/rc` with `sweep: Some(Sweep { axes: vec![] })` fails `run` with `P0010` whose message has `sweeps` and `Batch::run`; with `monte_carlo` the message has `mc`; with `optimize`, `optimize`
- [ ] `design.session(&spec.point())` of the same request runs

**Tests**: integration: `crates/piperine-api/tests/host/batch_contract.rs`
**Gate**: Build; Run api-host
**Commit**: `feat(api): a session refuses a batch request`

---

#### T18: The test modules of the lanes

**What**: Declare the test modules the lanes fill, each file holding its `//!` scope header alone: api `host`: `batch_engine`, `batch_sweep`, `batch_monte_carlo`, `batch_optimize`, `batch_keys`; api `memory`: `batch`; cli `commands`: `batches`; parity `source_host`: `batches`; guards `documentation`: `batches`.
**Where**: `crates/piperine-api/tests/host/main.rs`
**Also edits**: `crates/piperine-api/tests/memory/main.rs`, `crates/piperine-cli/tests/commands/main.rs`, `crates/piperine-parity/tests/source_host/main.rs`, `crates/piperine-repository-guards/tests/documentation/main.rs`, and the nine new module files
**Depends on**: T17
**Requirement**: SMO-01
**Lane**: contract
**Executor**: Sonnet

**Done when**:

- [ ] No target is added (`target_plan.tsv` is unchanged): every module joins an existing target
- [ ] Each new file has a `//!` header that says what it holds and names its lane

**Tests**: the build: nine empty modules compile
**Gate**: Build; `cargo test -p piperine-repository-guards --test suite`
**Commit**: `test(api): the test modules of the batch lanes`

---

#### T19: The fixtures, each run alone

**What**: Write the seven fixtures of design, "Fixtures" (the five of its table, `batch_stall.msl` and `batch_gap.msl` below), and pin each one's single run.
**Where**: `crates/piperine-api/tests/host/batch_contract.rs`
**Also edits**: `crates/piperine-api/tests/fixtures/batch_family.msl`, `batch_divider.msl`, `batch_size_rc.msl`, `batch_centre.msl`, `batch_ladder.msl`, `batch_stall.msl`, `batch_gap.msl`
**Depends on**: T18
**Requirement**: SMO-04, SMO-09, SMO-14, SMO-15
**Lane**: contract
**Executor**: Sonnet

**Done when**:

- [ ] `batch_stall.msl`, top `Stall`: params `gain: f64 = -1.0`, `drive: f64 = 1.0`; one node `out` with `I(out) <+ drive + gain * V(out) * V(out)` to ground; a `transient` reaction `on at(1u)` writes `target("push", gain)`. `drive + gain * v * v = 0` has a real root only for `gain < 0`, so the run fails in the solver for `gain >= 0`
- [ ] `batch_gap.msl`, top `Gap`: `x: f64 = 0.2 where x <= 0.4 || x >= 0.6`; `target("peak", 1.0 - (x - 0.7) * (x - 0.7))`
- [ ] `batch_size_rc.msl` also writes `target("spare_margin", -1.0)`
- [ ] `batch_contract::fixtures_run_alone` pins, from single runs: divider `Top.out` at 2 us is 0.5 under `ToleranceContract::DC_VOLTAGE`, `vout_window` passes; `size_rc` at its defaults has `bw_margin = 2e4 * TAU * 2e3 * 2e-10 - 1.0` and `area_margin = 0.8` to 1e-12 (plain arithmetic of the model, not a solved value); `Stall` runs at `gain = -1` and is `Failure::Solver` at `gain = 1` and at `gain = 0`; `Gap` at `x = 0.5` is `E0802`; `Ladder` builds at `sections = 2, 3, 4` and `sections` is structural in its metadata; `Centre` at `vth = 0.5` passes `trip_window` and at `vth = 0.52` fails it; `Rc` at 1 kHz has `mag(out)` above 0.99
- [ ] A form the tree of the day refuses is reported, not worked around; the fixture is then rewritten in forms the Book's listings run

**Tests**: integration: `crates/piperine-api/tests/host/batch_contract.rs`
**Gate**: Build; Run api-host
**Commit**: `test(api): the fixtures of the batch tests`

---

#### T20: `ToleranceContract::OPTIMUM`

**What**: Add the constant `OPTIMUM` (relative 1e-2, absolute 0) with the rationale "SMO-14: a derivative-free search is held to 1 % of its closed-form optimum"; no other constant moves.
**Where**: `crates/piperine-parity/src/contract.rs`
**Depends on**: T12
**Requirement**: SMO-14
**Lane**: contract
**Executor**: Sonnet

**Done when**:

- [ ] The constant's doc comment cites SMO-14 and U3; the contract's own table test lists it
- [ ] Recommended option of U3. If the user answers (b), this task is dropped and T46 uses the class they name

**Tests**: unit: the contract's table test in the file
**Gate**: Build; `cargo test -p piperine-parity --lib`
**Commit**: `feat(parity): the tolerance class of an optimum`

---

#### T21: Verify the contract

**What**: An Opus verifier compares T13 to T20 with design.md signature by signature and with host document B4, and runs each fixture's pinned run.
**Where**: `.specs/features/sweeps-montecarlo-optimization/verification.md`
**Depends on**: T16, T19, T20, T15
**Requirement**: SMO-01, SMO-04, SMO-09
**Lane**: verify
**Executor**: Opus

**Done when**:

- [ ] A section `Phase 1`: every type, field and signature of design "The batch types" is present with the same name and type; each difference is fixed in the code or, if the design was wrong, in design.md, before the lanes open
- [ ] The seven fixtures run as T19 pins them
- [ ] The head is announced as the base of the nine lanes

**Tests**: review: reruns `api-host`, `api-lib`
**Gate**: Build; Run api-host; Run api-lib
**Commit**: `docs(specs): verify the batch contract`

---

### Phase 2: nine lanes (no cargo)

#### T22: One point, run

**What**: `BatchPoint`, `PointRun`, `PointOutcome` and `BatchPoint::run`: a session of the design for the point's request, `set_value` for each value the design does not hold as structure, `run(&mut verdict)`; the first refusal or failure is the outcome. Adds `pub outcome: RunOutcome` to `PointResult` and fills it with a clone of `Session::outcome()` (the type is `host-analyses`'s, created by its phase 1, which lands before this lane opens).
**Where**: `crates/piperine-api/src/batch/point.rs`
**Depends on**: T21
**Requirement**: SMO-02, SMO-03
**Lane**: A engine
**Executor**: Sonnet

**Done when**:

- [ ] C19 (SMO-02, Sweeps over several axes AC 9): `batch_engine::smo02_ac9_a_failed_point_is_handed_over_and_the_batch_goes_on` passes (`api-host`)
- [ ] C20 (SMO-03, Sweeps over several axes AC 10): `batch_engine::smo03_ac10_a_value_axis_builds_nothing` passes (`api-host`)
- [ ] A point holds nothing of its design apart from its session: the session is made, run and dropped inside `BatchPoint::run`, so two points of a design whose firmware keeps mutable `static`s never overlap on one thread (design, "How a batch runs", the ruling on a firmware)
- [ ] The point's request is `spec.point()`, with the point's structural values added by `with_values` and the batch's token in `options.cancel`
- [ ] A value its `where` refuses ends the point with that `E0802` and no run
- [ ] `PointOutcome::shown` gives the `PointResult` (table and outcome, moved out) or a clone of the failure
- [ ] `batch_engine::smo01_a_point_keeps_its_run_outcome`: on a `transient` sweep of `batch_divider` with `fourier` set as `host-analyses` reads it, each point's `PointResult::outcome.fourier` equals the `fourier` of `Session::outcome()` of the run alone
- [ ] The tests go through `Sweep::run` (lane B) on `batch_stall` and `batch_family`; the sink is a test type that keeps `(index, values, is_ok, failure code)`

**Tests**: integration: `crates/piperine-api/tests/host/batch_engine.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): one point of a batch, run`

---

#### T23: One design per structure

**What**: `DesignCache`: `new`, `design(&mut self, spec, point)`, `builds()`; the key is the point's structural values as sorted `(path, text)`; a failed build is kept and returned to every later point with those values as `Failure::Structure`.
**Where**: `crates/piperine-api/src/batch/design_cache.rs`
**Depends on**: T22
**Requirement**: SMO-03
**Lane**: A engine
**Executor**: Sonnet

**Done when**:

- [ ] C21 (SMO-03, Sweeps over several axes AC 11): `batch_engine::smo03_ac11_each_distinct_structure_builds_once` passes (`api-host`)
- [ ] C63 (SMO-03, edge case 6): `batch_engine::smo03_edge_structural_points_give_the_same_table_with_one_job_and_four` passes (`api-host`)
- [ ] A point with no structural value, or with the base's own values, gets the base and builds nothing
- [ ] `CompiledDesign::variant` is called once per distinct key, on the calling thread
- [ ] A variant's `CompiledDesign::shares_state_between_sessions()` is left readable for the runner (T24): the cache returns the design, not a part of it
- [ ] `batch_engine::smo03_a_structure_that_does_not_build_fails_its_points_only`: `sections = 2, -1, 3` on `batch_ladder` gives points 0 and 2 with a table and point 1 with `Failure::Structure` whose `values` has `sections = -1`

**Tests**: integration: `crates/piperine-api/tests/host/batch_engine.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): one compiled design per structure`

---

#### T24: Workers, order, window and cancel

**What**: `BatchRunner::new`, `jobs()` and `run`: the coordinator takes points from the iterator, asks the cache for each design, feeds `jobs` scoped workers over channels, sends point `k` only while `k < delivered + 2 * jobs`, delivers in index order, and stops at the token.
**Where**: `crates/piperine-api/src/batch/runner.rs`
**Depends on**: T23
**Requirement**: SMO-07, SMO-19
**Lane**: A engine
**Executor**: Sonnet

**Done when**:

- [ ] C9 (SMO-19, The host core AC 9): `batch_engine::smo19_ac9_a_cancelled_batch_delivers_its_finished_points_first` passes (`api-host`)
- [ ] C32 (SMO-07, Monte Carlo AC 10): `batch_engine::smo07_ac10_points_reach_the_sink_in_index_order` passes (`api-host`)
- [ ] Design, "How a batch runs", steps 1 to 5, exactly; `jobs()` is `options.jobs`; else 1 when the design's `shares_state_between_sessions()` is true (a firmware's mutable `static`s are shared by all sessions of a process; ruling of 2026-12-23, for the user's review); else `std::thread::available_parallelism()`, else 1 (U1 (a)); `jobs == Some(0)` is `P0010`
- [ ] With `jobs == 1` no thread is started
- [ ] When `jobs` was not given, a point of a variant that shares state is sent only when no other point runs, and no other is sent until it is back
- [ ] The rule of the count is one method of the runner that takes the shared state as a `bool`, and a unit test in `runner.rs` holds it, `a_design_that_shares_state_runs_one_point_at_a_time`: `None` and `true` give 1; `Some(4)` and `true` give 4; `None` and `false` give `available_parallelism`. Until the `mcu-cosim` merge no design of the branch shares state (`extern "cosim"` is `P0001`); from that merge on, `batch_engine::a_firmware_batch_runs_on_one_thread_unless_told` sweeps a design with a firmware whose `static` counts the sessions inside it at once: at most 1 without `jobs`
- [ ] A worker's panic is caught at the join and returned as `Failure::Backend` naming the point's index
- [ ] After a cancel the running points finish or stop at their next step, the outcomes in order are delivered, and the result is `Failure::Cancelled`
- [ ] `batch_engine::smo07_a_slow_first_point_holds_back_the_window`: with `jobs = 2` and a sink that records the largest index seen when point 0 arrives, that index is 0, and no point above `delivered + 4` was started (read from a counter the test's sink and a `transient` fixture's record callback share)

**Tests**: integration: `crates/piperine-api/tests/host/batch_engine.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): the runner of a batch`

---

#### T25: The values of an axis and the grid

**What**: `SweepAxis::param`, `SweepAxis::values` and `SweepGrid` (`of`, `labels`, `len`, `Iterator<Item = BatchPoint>`, the last axis fastest).
**Where**: `crates/piperine-api/src/batch/axis.rs`
**Depends on**: T21
**Requirement**: SMO-01, SMO-02
**Lane**: B sweeps
**Executor**: Sonnet

**Done when**:

- [ ] C14 (SMO-01, Sweeps over several axes AC 4): `batch::axis::tests::smo01_ac4_a_log_axis_is_even_in_the_logarithm` passes (`api-lib`)
- [ ] C17 (SMO-02, Sweeps over several axes AC 7): `batch::axis::tests::smo02_ac7_an_axis_with_no_point_is_p0010` passes (`api-lib`)
- [ ] `Linear` follows the `dc` sweep's rule (`request/grid.rs`): `from + k * step` for `k` up to `floor((to - from) / step + 1e-9)`
- [ ] `Log`: `from * (to / from).powf(k / (points - 1))`, the first exactly `from`, the last exactly `to`; `points = 1` gives `from`
- [ ] Unit tests in the file, besides C14 and C17: `Linear { from: 1e3, to: 3e3, step: 1e3 }` gives exactly `[1000.0, 2000.0, 3000.0]`; `Linear { from: 3.0, to: 1.0, step: -1.0 }` gives `[3.0, 2.0, 1.0]`; a grid of axes with 2 and 3 values has `len() == 6` and its points 0 to 5 hold `(a0,b0) (a0,b1) (a0,b2) (a1,b0) (a1,b1) (a1,b2)`
- [ ] `SweepGrid::of` resolves each param with `ParamPath::resolve` (`E0801`) and refuses a param named twice by its full path (`P0010`); its labels are the full paths

**Tests**: unit in the file
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): the points of a sweep`

---

#### T26: `Sweep::run`

**What**: `Sweep::run`: the grid through `BatchRunner`, every point to the sink, and the table: the axes' paths, then the columns of the first point that ran; each row prefixed by the point's values; a failed point adds no row; a point with other columns fails with `P0010`.
**Where**: `crates/piperine-api/src/batch/sweep.rs`
**Depends on**: T25
**Requirement**: SMO-01, SMO-02, SMO-03
**Lane**: B sweeps
**Executor**: Sonnet

**Done when**:

- [ ] C11 (SMO-01, Sweeps over several axes AC 1): `batch_sweep::smo01_ac1_two_axes_give_the_product_outermost_first` passes (`api-host`)
- [ ] C12 (SMO-01, Sweeps over several axes AC 2): `batch_sweep::smo01_ac2_the_dc_sweep_is_the_innermost_axis` passes (`api-host`)
- [ ] C13 (SMO-01, Sweeps over several axes AC 3): `batch_sweep::smo01_ac3_values_are_taken_in_the_order_given` passes (`api-host`)
- [ ] C16 (SMO-02, Sweeps over several axes AC 6): `batch_sweep::smo02_ac6_an_axis_of_no_param_is_e0801_before_any_point` passes (`api-host`)
- [ ] C18 (SMO-02, Sweeps over several axes AC 8): `batch_sweep::smo02_ac8_a_point_failing_where_is_skipped_with_e0802` passes (`api-host`)
- [ ] C22 (SMO-03, Sweeps over several axes AC 12): `batch::sweep::tests::smo03_ac12_a_point_with_other_columns_fails_with_p0010` passes (`api-lib`)
- [ ] The table is assembled by a type of this file (`SweepTable`: `new(labels)`, `push(&mut self, outcome: &PointOutcome) -> Result<(), Failure>`, `table(self) -> Table`), which the unit test of C22 drives with hand-built tables
- [ ] An empty `axes` is `P0010`; a sweep whose every point failed returns a table with the axis columns and no row
- [ ] "Bit for bit" in C11 and C13: each family's cells equal the cells of `design.session(&spec.with_values(point))` run alone, reals by `to_bits`
- [ ] The tests name the fixtures `batch_family`, `batch_divider`, `batch_size_rc`, `batch_ladder` of T19 and an `ac` request from 1e3 to 1e5, 2 points per decade

**Tests**: integration: `crates/piperine-api/tests/host/batch_sweep.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): a sweep over several axes`

---

#### T27: The generator

**What**: `DrawGenerator`: `new`, `mix`, `hash`, `word`, `unit`, `deviate` (Wichura AS241 PPND16, the coefficients and the order of operations of `reference/draws.py`).
**Where**: `crates/piperine-api/src/batch/generator.rs`
**Depends on**: T21
**Requirement**: SMO-06
**Lane**: C draws
**Executor**: Sonnet

**Done when**:

- [ ] Unit tests in the file pin, all exact: `mix` chained as SplitMix64 from the state 1234567 gives 6457827717110365317, 3203168211198807973, 9817491932198370423; `hash("a") == 0xaf63dc4c8601ec8c`
- [ ] `word(7, 0, "Top.r1.r") == 16339101393340797742`, `unit` bits `0x3fec5804c4c46562`, `deviate` bits `0x3ff3446a7fc77659`; `word(7, 1, ..) == 6721346344928051632`, `deviate` bits `0xbfd6323a33a44fd5`; `word(7, 0, "Top.r2.r") == 7302542662914513677`, `deviate` bits `0xbfd0e627c98db9c7`; `word(7, 0, "Resistor::r") == 3682127426801790367`
- [ ] `deviate` of the units 0.5, 0.25, 0.975, 0.001 and 1e-12 (through a `pub(crate)` method `DrawGenerator::normal(unit: f64) -> f64` that `deviate` calls) equals the values `reference/draws.py` prints, by `to_bits` for the first three and to 2 ULP for the two tails (they call `ln`)
- [ ] The coefficient tables are `const` arrays of a type of this file, copied digit for digit from `reference/draws.py`

**Tests**: unit in the file
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): the generator of a draw`

---

#### T28: What a `vary` entry draws

**What**: `DrawTarget` (with `value(&self, generator, draw) -> f64`) and `VaryTargets` (`of`, `draw`).
**Where**: `crates/piperine-api/src/batch/vary.rs`
**Depends on**: T27
**Requirement**: SMO-04, SMO-05
**Lane**: C draws
**Executor**: Sonnet

**Done when**:

- [ ] C24 (SMO-04, Monte Carlo AC 2): `batch::vary::tests::smo04_ac2_a_normal_draw_is_mean_plus_sigma_times_the_deviate` passes (`api-lib`)
- [ ] C25 (SMO-04, Monte Carlo AC 3): `batch::vary::tests::smo04_ac3_a_uniform_draw_is_inside_its_bounds` passes (`api-lib`)
- [ ] C28 (SMO-05, Monte Carlo AC 6): `batch_monte_carlo::smo05_ac6_an_unknown_param_module_or_a_duplicate_is_refused` passes (`api-host`)
- [ ] Design, "The generator": the label is the full path for a path entry and for each instance of a `per = "instance"` entry, and the entry as written for `per = "global"`; `Normal` is `mean + sigma * deviate`, `Uniform` is `lo + (hi - lo) * unit`, `UniformAround` is `mean + d * (2.0 * unit - 1.0)`, `Relative(r)` is `r * mean.abs()`
- [ ] `Module::param` matches every instance whose module, as the IR records it for the instance (its declared name, through an alias and for a generic), is `Module`, in the order of the instance table
- [ ] `of` refuses: no param or no instance (`E0801`), a param reached by two entries (`P0010` naming its full path), a `per = Global` on a path entry (`P0010`), a negative spread, `lo > hi`, a param that is not an `f64` (`P0010`)
- [ ] The test of C28 is in `batch_monte_carlo.rs` and goes through `MonteCarlo::run`; this task writes it

**Tests**: unit in the file; integration: `crates/piperine-api/tests/host/batch_monte_carlo.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): the targets of a vary entry`

---

#### T29: `MonteCarlo::run` and its report

**What**: `MonteCarlo::run`, `DrawOutcome::passed`, `MonteCarloReport::table` and `passed`: the targets from a session of the request that is never run, `draws` points through `BatchRunner`, each outcome folded into a `DrawOutcome`, the yield.
**Where**: `crates/piperine-api/src/batch/monte_carlo.rs`
**Depends on**: T28
**Requirement**: SMO-04, SMO-06, SMO-07, SMO-08
**Lane**: C draws
**Executor**: Sonnet

**Done when**:

- [ ] C23 (SMO-04, Monte Carlo AC 1): `batch_monte_carlo::smo04_ac1_one_row_per_draw` passes (`api-host`)
- [ ] C26 (SMO-04, Monte Carlo AC 4): `batch_monte_carlo::smo04_ac4_a_global_entry_gives_every_instance_the_same_deviate` passes (`api-host`)
- [ ] C27 (SMO-04, Monte Carlo AC 5): `batch_monte_carlo::smo04_ac5_an_instance_entry_draws_once_per_instance` passes (`api-host`)
- [ ] C30 (SMO-06, Monte Carlo AC 8): `batch_monte_carlo::smo06_ac8_one_thread_and_eight_give_the_same_report` passes (`api-host`)
- [ ] C31 (SMO-06, Monte Carlo AC 9): `batch_monte_carlo::smo06_ac9_adding_a_param_moves_no_other_draw` passes (`api-host`)
- [ ] C33 (SMO-07, Monte Carlo AC 11): `batch_monte_carlo::smo07_ac11_a_failed_draw_is_reported_and_the_others_run` passes (`api-host`)
- [ ] C34 (SMO-07, Monte Carlo AC 12): `batch_monte_carlo::smo07_ac12_a_draw_failing_where_is_not_simulated` passes (`api-host`)
- [ ] C36 (SMO-08, Monte Carlo AC 14): `batch_monte_carlo::smo08_ac14_a_row_gives_values_margins_and_verdicts` passes (`api-host`)
- [ ] C37 (SMO-08, Monte Carlo AC 15): `batch_monte_carlo::smo08_ac15_the_yield_is_the_share_of_passing_draws` passes (`api-host`)
- [ ] C59 (SMO-04, edge case 2): `batch_monte_carlo::smo04_edge_a_draw_is_around_the_value_params_gives` passes (`api-host`)
- [ ] C61 (SMO-07, edge case 4): `batch_monte_carlo::smo07_edge_a_draw_outside_its_box_is_not_clipped` passes (`api-host`)
- [ ] C62 (SMO-08, edge case 5): `batch_monte_carlo::smo08_edge_every_draw_failing_where_gives_a_yield_of_zero` passes (`api-host`)
- [ ] The mean of each target is read from `Params` of `design.session(&spec.point())`, so it is the value after the request's `params`
- [ ] A draw passes when it ran, every `require` passed, no `fatal` was called and every name of `constraints` has a margin at or above 0; a name of `constraints` the first draw that ran does not write is `E0801`
- [ ] The table of a point is handed to the sink and dropped; the report keeps no table
- [ ] `draws == 0` and an empty `vary` are `P0010`
- [ ] The exact bits of C26, C27 and C59 are those of `reference/draws.py`; the 64-draw and 16-draw runs use seed 7 and `batch_divider` on a `transient` to 2 us

**Tests**: integration: `crates/piperine-api/tests/host/batch_monte_carlo.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): a monte carlo run and its yield`

---

#### T30: The memory of a batch

**What**: The memory test: the peak live heap of a Monte Carlo run does not grow with its draws beyond its report.
**Where**: `crates/piperine-api/tests/memory/batch.rs`
**Depends on**: T29
**Requirement**: SMO-07
**Lane**: C draws
**Executor**: Sonnet

**Done when**:

- [ ] C35 (SMO-07, Monte Carlo AC 13): `batch::smo07_ac13_four_hundred_draws_hold_no_more_than_one_hundred` passes (`api-memory`)
- [ ] Measured as `memory.rs` measures a run (the same `HEAP` counter, the same lock), around `MonteCarlo::run` on one design built before the measurement, `jobs = Some(4)`, an `Unwatched` sink
- [ ] 100 draws then 400 draws of `batch_divider`; the difference of the peaks is at most `300 * 1024` bytes

**Tests**: integration: `crates/piperine-api/tests/memory/batch.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `test(api): the memory of a batch is bounded`

---

#### T31: The box of a `where`

**What**: `WhereBox::of(ir, path)`: each conjunct of the param's `where` that compares the param with a constant gives a bound; any other gives none.
**Where**: `crates/piperine-api/src/batch/bounds.rs`
**Depends on**: T21
**Requirement**: SMO-10
**Lane**: D search
**Executor**: Sonnet

**Done when**:

- [ ] C41 (SMO-10, Optimization AC 3): `batch_optimize::smo10_ac3_no_candidate_leaves_the_box_of_its_where` passes (`api-host`)
- [ ] Reads `BodyParam::check` in the form the tree of the day has (after `spec-closure` phase 8b); `a && b` is split; `p >= k`, `p > k`, `k <= p`, `k < p` give `lo = k`; the mirror gives `hi`; two lower bounds keep the larger
- [ ] A `||`, a call, another param or a non-constant gives no bound for that conjunct and is never an error
- [ ] The test of C41 is in `batch_optimize.rs` and goes through `Optimize::run`; this task writes it after T33's signatures

**Tests**: integration: `crates/piperine-api/tests/host/batch_optimize.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): the box a where gives a param`

---

#### T32: The simplex search

**What**: `CandidateRank`, `SearchEnd` and `SimplexSearch::run`, the search of `reference/nelder_mead.py`.
**Where**: `crates/piperine-api/src/batch/search.rs`
**Depends on**: T21
**Requirement**: SMO-09, SMO-12
**Lane**: D search
**Executor**: Sonnet

**Done when**:

- [ ] Reflection 1, expansion 2, contraction 0.5, shrink 0.5; the first simplex is the start plus one vertex per coordinate moved by 0.05, inward when that leaves `[0, 1]` of a bounded coordinate; candidates are clipped before they are judged; it stops when every vertex is within 1e-6 of the best in every coordinate or at `max_iterations`; a simplex that came together is followed by a poll (design, "The poll") and a new simplex from its best vertex, and the search ends when neither finds a better rank
- [ ] The first simplex and a shrink are handed to `judge` as one list
- [ ] Unit tests in the file: ranks order as `(0, 0.0) < (1, -5.0) < (1, -0.1) < (2, -3.0) < (2, 0.5)`; on the bowl `(2, -((x - 0.3)^2 + (y - 0.6)^2))` from `(0.9, 0.1)`, both bounded, the end is `Converged` with both coordinates within 1e-5 of (0.3, 0.6); on the same bowl with class 1 for `x + y > 0.5` (score `0.5 - x - y`) the end is within 1e-4 of (0.1, 0.4); with `max_iterations = 3` the end is `MaxIterations`
- [ ] The constrained optimum (0.1, 0.4) is the projection of (0.3, 0.6) on `x + y = 0.5`; run `reference/nelder_mead.py`'s search on it first and report if it does not reach 1e-4

**Tests**: unit in the file
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): the bounded simplex search`

---

#### T33: `Optimize::run` over targets

**What**: `Optimize::run` for `Objective::Targets`: the checks, the boxes and the start from the base design, a `judge` that runs each list of candidates through `BatchRunner` and ranks them, the report or `Failure::Infeasible`.
**Where**: `crates/piperine-api/src/batch/optimize.rs`
**Depends on**: T31, T32
**Requirement**: SMO-09, SMO-10, SMO-11, SMO-12, SMO-13
**Lane**: D search
**Executor**: Sonnet

**Done when**:

- [ ] C39 (SMO-09, Optimization AC 1): `batch_optimize::smo09_ac1_the_best_candidate_is_feasible_and_better_than_the_start` passes (`api-host`)
- [ ] C40 (SMO-09, Optimization AC 2): `batch::optimize::tests::smo09_ac2_sum_adds_the_objective_margins` passes (`api-lib`)
- [ ] C42 (SMO-10, Optimization AC 4): `batch_optimize::smo10_ac4_a_candidate_failing_where_is_never_simulated` passes (`api-host`)
- [ ] C43 (SMO-11, Optimization AC 5): `batch_optimize::smo11_ac5_the_report_gives_best_margins_candidates_and_stop` passes (`api-host`)
- [ ] C44 (SMO-11, Optimization AC 6): `batch_optimize::smo11_ac6_an_unknown_target_is_e0801` passes (`api-host`)
- [ ] C45 (SMO-11, Optimization AC 7): `batch_optimize::smo11_ac7_method_gradient_is_refused_by_name` passes (`api-host`)
- [ ] C46 (SMO-11, Optimization AC 8): `batch_optimize::smo11_ac8_no_vary_no_objective_a_duplicate_or_a_non_real_is_p0010` passes (`api-host`)
- [ ] C47 (SMO-12, Optimization AC 9): `batch_optimize::smo12_ac9_no_feasible_candidate_names_the_worst_constraint` passes (`api-host`)
- [ ] C48 (SMO-12, Optimization AC 10): `batch_optimize::smo12_ac10_a_candidate_whose_run_fails_ranks_below_one_that_ran` passes (`api-host`)
- [ ] `Method::Gradient` is refused first: `P0010`, "`method = \"gradient\"` waits for the feature `gradients`; the method of today is `nelder-mead`"
- [ ] Rank: class 0 for a candidate not simulated or whose run failed; class 1 with minus (the sum of the constraint shortfalls, plus 1 per failing `require`, plus 1 for a `fatal`); class 2 with the objectives combined by a method `Optimize::combined(&self, margins: &[f64]) -> f64`
- [ ] `max_iterations == 0` means the default, 200 per varied param
- [ ] `candidates` counts the points that ran; every candidate, run or not, reaches the sink with its values
- [ ] `margins` lists the objectives then the constraints at the best candidate
- [ ] Start values and defaults: `batch_size_rc` from `r = 2e3`, `c = 2e-10`

**Tests**: unit in the file; integration: `crates/piperine-api/tests/host/batch_optimize.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): an optimization over targets`

---

#### T34: The yield as the objective

**What**: `Optimize::run_yield(&self, monte_carlo: &MonteCarlo, design, spec, options, sink)`: the rank of a candidate is `(2, yield_share)` of `MonteCarlo::run` on `spec.with_values(candidate)`, with the batch's `jobs` given to the draws and the candidates run one at a time.
**Where**: `crates/piperine-api/src/batch/optimize.rs`
**Depends on**: T33
**Requirement**: SMO-15
**Lane**: D search
**Executor**: Sonnet

**Done when**:

- [ ] The seed is the request's at every candidate; the sink sees one point per candidate, its outcome the candidate's `MonteCarloReport::table()`
- [ ] `margins` of the report is `[("yield", share)]`
- [ ] `batch_optimize::smo15_two_candidates_at_one_point_have_one_yield`: `max_iterations = 1` from `vth = 0.49` on `batch_centre` (40 draws, seed 11): the yield of candidate 0 equals `MonteCarlo::run` called directly with `vth = 0.49`, by `to_bits`
- [ ] Add `run_yield` to design.md's list of signatures in this commit's merge note (T50)

**Tests**: integration: `crates/piperine-api/tests/host/batch_optimize.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): an optimization of the yield`

---

#### T35: The batch keys of a run table

**What**: `BatchKeys`: reads `sweeps`, `mc`, `vary`, `optimize`, `jobs` from the run table into `Sweep`, `MonteCarlo`, `Optimize` and `jobs`, every fault a `P0010` at the key's span; the five names join `RUN_KEYS`.
**Where**: `crates/piperine-api/src/request/batch_keys.rs`
**Also edits**: `crates/piperine-api/src/request.rs` (`RUN_KEYS`, `Keys`, `mod`), `request/run_table.rs` (the arm), `request/rules.rs` (the call in `spec()`)
**Depends on**: T21
**Requirement**: SMO-02, SMO-05, SMO-11
**Lane**: E keys
**Executor**: Sonnet

**Done when**:

- [ ] C29 (SMO-05, Monte Carlo AC 7): `batch_keys::smo05_ac7_bad_draws_spread_or_bounds_are_p0010` passes (`api-host`)
- [ ] Design, "Request keys": the table of keys, exactly; an unknown key inside a table is `P0010` naming it
- [ ] `RUN_KEYS` grows by five and the two pins of its length are re-pinned to the count of the day plus five (37 + 5 = 42 after `spec-closure` T407); the commit message's body says the count
- [ ] `mc.constraints` fills `MonteCarlo::constraints`; `optimize.objective`, `combine`, `method`, `max_iterations` take the defaults of T13 when absent
- [ ] `jobs = 0` and a `jobs` that is not a whole number are `P0010`
- [ ] `batch_keys::smo01_the_keys_of_the_design_are_read`: the three `[run.*]` tables of design "Request keys", written in a project under `TMPDIR`, give exactly the `Sweep`, `MonteCarlo` and `Optimize` values the design's text states (compared with `==`)

**Tests**: integration: `crates/piperine-api/tests/host/batch_keys.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): the batch keys of a run table`

---

#### T36: The batch flags, read

**What**: `BatchKeys` reads the flag texts of `RequestOverrides`: `--sweeps <path>=<from>:<to>:<step>` or `<path>=<v1>,<v2>,..`; `--mc draws=<n>,seed=<s>`; `--vary <param>=<dist>,<key>=<value>,..`; a flag list replaces its key.
**Where**: `crates/piperine-api/src/request/batch_keys.rs`
**Depends on**: T35
**Requirement**: SMO-02, SMO-05
**Lane**: E keys
**Executor**: Sonnet

**Done when**:

- [ ] A value of `--sweeps` that reads as a number is `HostValue::Real`, `true` and `false` are `Bool`, anything else is `Text`
- [ ] A fault is `Failure::Host { code: "P0010" }` naming the flag
- [ ] `batch_keys::smo02_the_flag_texts_are_read`: `r1.r=1e3:3e3:1e3` is `Linear { from: 1000.0, to: 3000.0, step: 1000.0 }`; `r1.r=1e3,4e3` is `Values [Real(1000.0), Real(4000.0)]`; `corner=Fast,Slow` is `Values [Text("Fast"), Text("Slow")]`; `draws=64,seed=7` is `draws: 64, seed: 7`; `Resistor::r=normal,rel=0.01,per=global` is `Normal { Relative(0.01) }`, `Global`; `r1.r=uniform,lo=900,hi=1100` is `Uniform { lo: 900.0, hi: 1100.0 }`; `r1.r=1e3:` and `draws=x` are `P0010`

**Tests**: integration: `crates/piperine-api/tests/host/batch_keys.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): the batch flags of a request, read`

---

#### T37: `Batch::of` and `Batch::run`

**What**: `Batch::of` (which batch a request asks, the combinations it refuses) and `Batch::run` (the dispatch; a swept Monte Carlo runs `MonteCarlo::run` on `spec.with_values(point)` at each point of the grid, in order).
**Where**: `crates/piperine-api/src/batch/request.rs`
**Depends on**: T36
**Requirement**: SMO-04, SMO-11
**Lane**: E keys
**Executor**: Sonnet

**Done when**:

- [ ] C58 (SMO-04, edge case 1): `batch_keys::smo04_edge_a_swept_monte_carlo_uses_the_same_deviates_at_every_point` passes (`api-host`)
- [ ] C60 (SMO-11, edge case 3): `batch_keys::smo11_edge_optimize_with_sweeps_or_plain_mc_is_p0010` passes (`api-host`)
- [ ] `of` refuses with `P0010` naming the keys: `optimize` with `sweeps`; `optimize` with `mc` unless `objective = "yield"`; `objective = "yield"` without `mc`; `mc` without `vary`; `vary` without `mc`; a `plot`, a `csv` or a `records` file with `mc` or `optimize`
- [ ] `run` gives `BatchReport::Sweep`, `MonteCarlo`, `SweptMonteCarlo` (one `SweptReport` per grid point, the points' values as given) or `Optimize` (`run_yield` for `YieldOptimize`)
- [ ] In a swept Monte Carlo the sink's index counts every draw of every point, 0 to `points * draws - 1`, and its values are the sweep's then the draw's
- [ ] `options.jobs` falls back to `spec.jobs` here: `Batch::run` builds the `BatchOptions` the loops receive

**Tests**: integration: `crates/piperine-api/tests/host/batch_keys.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(api): the batch a request asks`

---

#### T38: The batch flags

**What**: Four `ArgumentRow`s: `--sweeps` and `--vary` (repeatable texts), `--mc` (a text), `--jobs` (a whole number), each filling its field of `RequestOverrides`; `optimize` has no flag (U2 (a)).
**Where**: `crates/piperine-cli/src/cli.rs`
**Depends on**: T21
**Requirement**: SMO-02
**Lane**: F cli
**Executor**: Sonnet

**Done when**:

- [ ] The help of each row gives its form in one line, as the rows beside it do
- [ ] `usage::smo02_the_batch_flags_are_listed`: `piperine run --help` has the four flags and no `--optimize`
- [ ] If the user answers U2 (b), this task gains the optimization's flags; nothing else changes

**Tests**: integration: `crates/piperine-cli/tests/commands/usage.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(cli): the flags of a batch`

---

#### T39: The lines of a batch

**What**: `BatchLines`: the header of a batch, the line of a failed point, the Monte Carlo table and its yield line, the candidate line, the `best:` and `stopped:` lines, as design "The command line" shows them; numbers by `RenderNumber`.
**Where**: `crates/piperine-cli/src/render/batch.rs`
**Also edits**: `crates/piperine-cli/src/render.rs` or its `mod` list (`mod batch;`)
**Depends on**: T21
**Requirement**: SMO-08, SMO-13
**Lane**: F cli
**Executor**: Sonnet

**Done when**:

- [ ] One method per line kind, each returning a `String`; no method prints
- [ ] Unit tests in the file, exact text: `header("family", "ac", "Rc", "3 points", 4)` is `run family: ac, top Rc, 3 points, 4 at once`; `failed_point(2, [("Top.r1.r", Real(4000.0))], "E0802: r must be positive")` is `point 2 (Top.r1.r = 4000): E0802: r must be positive`; `yield_line(863, 1000)` is `yield: 86.3 % (863 of 1000 draws)`; `yield_line(64, 64)` is `yield: 100 % (64 of 64 draws)`; `stopped(Converged, 266)` is `stopped: converged after 266 candidates`; `stopped(MaxIterations, 400)` is `stopped: max_iterations after 400 candidates`
- [ ] `candidate(0, values, margins, state)` is `candidate 0: Top.r = 2000, Top.c = 2e-10 | bw_margin = <text>, area_margin = 0.8 | feasible`, with `<text>` the `RenderNumber` text of the margin; the states are `feasible`, `infeasible`, `not simulated: <code>`, `failed: <code>`

**Tests**: unit in the file
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(cli): the lines a batch prints`

---

#### T40: `BatchCommand`

**What**: `BatchCommand::run(project, spec, batch, settings, judge: bool) -> ExitCode`: builds the `CompiledDesign` (announcing `rustc` as `run` does), runs `Batch::run` with a sink that prints each point through `BatchLines`, prints the report, and gives the exit code.
**Where**: `crates/piperine-cli/src/commands/batch.rs`
**Also edits**: `crates/piperine-cli/src/commands.rs` or its `mod` list (`mod batch;`)
**Depends on**: T39
**Requirement**: SMO-08, SMO-13
**Lane**: F cli
**Executor**: Sonnet

**Done when**:

- [ ] Exit 0 done; 1 when a sweep point failed in its analysis (a point skipped by a `where` does not count), when `judge` and a Monte Carlo report's `passed()` is false, when `judge` and a sweep point's or the best candidate's verdict failed, or when the batch returned a failure
- [ ] The header says how many run at once (`BatchRunner`'s rule is the library's; the command reads `spec.jobs` or `available_parallelism`)
- [ ] A sweep's table is printed as `run` prints a table, and takes `csv` and `plot` as any table
- [ ] What a point's `RunOutcome` holds beside its rows (its Fourier tables) is printed after the point's rows by the method `host-analyses` gives `RunCommand` for a single run; this command writes no printing of its own for it

**Tests**: integration: `crates/piperine-cli/tests/commands/batches.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(cli): the command line runs a batch`

---

#### T41: `run` and `test` take a batch

**What**: One branch in `piperine run` and one in `piperine test`: when `Batch::of(&spec)` is `Some`, `BatchCommand::run` (with `judge` for `test`); the test project `batches` and the tests of the three loops on the command line.
**Where**: `crates/piperine-cli/tests/commands/batches.rs`
**Also edits**: `crates/piperine-cli/src/commands/run.rs`, `commands/test.rs`, `crates/piperine-cli/tests/projects/batches/*`
**Depends on**: T38, T40
**Requirement**: SMO-02, SMO-08, SMO-13
**Lane**: F cli
**Executor**: Sonnet

**Done when**:

- [ ] C15 (SMO-02, Sweeps over several axes AC 5): `batches::smo02_ac5_sweeps_flags_replace_the_key` passes (`cli-commands`)
- [ ] C38 (SMO-08, Monte Carlo AC 16): `batches::smo08_ac16_test_fails_a_monte_carlo_with_a_failing_draw` passes (`cli-commands`)
- [ ] C49 (SMO-13, Optimization AC 11): `batches::smo13_ac11_one_line_per_candidate` passes (`cli-commands`)
- [ ] `crates/piperine-cli/tests/projects/batches/Piperine.toml` has the runs `family` (`batch_family`, `ac`, `sweeps` over `r1.r = [1e3, 2e3, 4e3]`), `yield` (`batch_divider`, 64 draws, seed 7, `Resistor::r` normal `rel = 0.01` per instance), `size_rc` (the `optimize` table of the design) and copies of the three fixtures of T19
- [ ] The tests read the binary's output and exit code as `commands/run.rs` does
- [ ] `batches::smo02_a_family_is_the_run_alone`: the rows of the family `r1.r = 2e3` in `piperine run family` are the rows of `piperine run family --sweeps r1.r=2e3` and carry the same text as `piperine run family_alone --param r1.r=2e3` after its first column

**Tests**: integration: `crates/piperine-cli/tests/commands/batches.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(cli): run and test take a batch`

---

#### T42: The native batch calls

**What**: `PyBatch`: `_Project.sweep`, `_Project.monte_carlo`, `_Project.optimize` over `Batch::run`, with the GIL released, an `on_point` callable as the `BatchSink` (called with the GIL, on the calling thread), a token that `KeyboardInterrupt` cancels, and the reports as native classes; the five keys join `KEYS`.
**Where**: `crates/piperine-python/src/batch.rs`
**Also edits**: `crates/piperine-python/src/lib.rs` (registration), `src/request.rs` (`KEYS`)
**Depends on**: T21
**Requirement**: SMO-21
**Lane**: G python
**Executor**: Sonnet

**Done when**:

- [ ] Each call builds the request from the run's name and the keywords as `session` does, sets the batch from the arguments that are not `None`, and builds one `CompiledDesign`
- [ ] `on_point(index, values: dict, result)`: `result` is a `PointResult` (`table`, `outcome`: the Python `Outcome` of `host-analyses`) or an exception instance of the failure's class
- [ ] An exception raised by `on_point` cancels the token and is raised again when the batch returns; `KeyboardInterrupt` is checked by `Python::check_signals` at each point
- [ ] `KEYS` grows by five and its length pin moves with it (the count of the day plus five)

**Tests**: pytest: `crates/piperine-python/tests/test_batches.py`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(python): the native batch calls`

---

#### T43: The Python batch facade

**What**: `python/piperine/batch.py`: `Axis` (`linear`, `values`, `log`), `normal`, `uniform`, `MonteCarloReport` (`draws`, `yield_share`, `table()`, `passed`), `Draw` (`index`, `values`, `targets`, `requires`, `fatal`, `failure`), `OptimizeReport` (`best`, `margins`, `candidates`, `stopped`); `Project.sweep`, `Project.monte_carlo`, `Project.optimize`.
**Where**: `crates/piperine-python/python/piperine/batch.py`
**Also edits**: `python/piperine/{__init__.py,project.py,_piperine.pyi}`
**Depends on**: T42
**Requirement**: SMO-21
**Lane**: G python
**Executor**: Sonnet

**Done when**:

- [ ] Design, "Python": the three signatures; every batch argument defaults to `None` (the run table's key stands)
- [ ] `stopped` is `"converged"` or `"max_iterations"`; `requires` maps a name to a `bool`
- [ ] Type stubs in `_piperine.pyi` and exports in `__init__.py` for every new name

**Tests**: pytest: `crates/piperine-python/tests/test_batches.py`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `feat(python): sweep, monte carlo and optimize on a project`

---

#### T44: The Python tests and the ledger rows

**What**: `test_batches.py` and the rows of `host_surface.tsv` and `api_cases.tsv` for every type of design "The batch types".
**Where**: `crates/piperine-python/tests/test_batches.py`
**Also edits**: `crates/piperine-python/tests/{host_surface.tsv,api_cases.tsv,test_request_keys.py}`
**Depends on**: T43
**Requirement**: SMO-21
**Lane**: G python
**Executor**: Sonnet

**Done when**:

- [ ] C52 (SMO-21, The Python host AC 1): `test_batches.py::test_the_three_loops_return_what_rust_returns` passes (`py`)
- [ ] C53 (SMO-21, The Python host AC 2): `test_batches.py::test_a_cancelled_batch_raises_cancelled_error` passes (`py`)
- [ ] C54 (SMO-21, The Python host AC 3): `test_batches.py::test_keyboard_interrupt_cancels_the_batch` passes (`py`)
- [ ] The fixtures are read from `crates/piperine-api/tests/fixtures/` by the path `conftest.py` gives the repository
- [ ] Rows: each batch type bound to its Python member; `BatchSink`, `Unwatched`, `BatchOptions`, `Batch`, `BatchReport`, `SweptReport`, `Spread`, `DrawScope`, `Distribution`, `Combine`, `Method`, `Objective` are exceptions with their reason (a callable; keywords; the three methods; keyword values)
- [ ] `test_request_keys.py`'s list of keys gains the five

**Tests**: pytest: `crates/piperine-python/tests/test_batches.py`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `test(python): the batch calls and their ledger rows`

---

#### T45: Sweeps and draws against their closed forms

**What**: The parity tests of the family and of the divider's statistics.
**Where**: `crates/piperine-parity/tests/source_host/batches.rs`
**Depends on**: T21
**Requirement**: SMO-01, SMO-04, SMO-08
**Lane**: H oracles
**Executor**: Sonnet

**Done when**:

- [ ] `batches::smo01_each_family_matches_the_rc_closed_form`: `batch_family` over `r1.r = 1e3, 2e3, 4e3`, `ac` 1e3 to 1e7, 10 per decade: every row's magnitude and phase agree with `1 / sqrt(1 + (2 pi f r c)^2)` and `-atan(2 pi f r c)` under `ToleranceContract::AC_MAGNITUDE` and `AC_PHASE`, through `ToleranceContract::assert`
- [ ] `batches::smo04_the_divider_spread_matches_its_closed_form`: 1000 draws, seed 7, two resistors normal `rel = 0.01` per instance; with `v_k = r2 / (r1 + r2)` read from each draw's `vout_margin` and the node print, the sample standard deviation is within `STATISTICAL_STANDARD_ERRORS * 0.0035355339 / sqrt(2 * 999)` of 0.0035355339059327378 and the mean within `STATISTICAL_STANDARD_ERRORS * 0.0035355339 / sqrt(1000)` of 0.5 (`reference/draws.py` gives 0.003458119641335036 and 0.5000584332168652 for the closed-form `v_k`)
- [ ] `batches::smo08_the_divider_yield_matches_its_closed_form`: the yield of the same run is within `STATISTICAL_STANDARD_ERRORS * sqrt(p * (1 - p) / 1000)` of `p = erf(0.005 / 0.0035355339059327378 / sqrt(2))` (`reference/draws.py` gives 863 of 1000)
- [ ] No tolerance is written in the file: every bound is a constant of `ToleranceContract`

**Tests**: integration: `crates/piperine-parity/tests/source_host/batches.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `test(parity): sweeps and draws against closed forms`

---

#### T46: The optimum and the yield against their closed forms

**What**: The parity tests of `size_rc` and of the centring.
**Where**: `crates/piperine-parity/tests/source_host/batches.rs`
**Depends on**: T45
**Requirement**: SMO-14, SMO-15
**Lane**: H oracles
**Executor**: Sonnet

**Done when**:

- [ ] C50 (SMO-14, Optimization AC 12): `batches::smo14_ac12_size_rc_reaches_its_closed_form_optimum` passes (`parity-host`)
- [ ] C51 (SMO-15, Yield optimization AC 1): `batches::smo15_ac1_centring_raises_the_yield_to_its_closed_form` passes (`parity-host`)
- [ ] C50: `Optimize { vary: [r, c], objectives: [bw_margin], constraints: [area_margin], .. }` from the fixture's defaults; `best` agrees with (1e4, 1e-9) under `ToleranceContract::OPTIMUM` (`reference/nelder_mead.py` ends 4e-5 away after 306 candidates)
- [ ] C51: `Optimize { vary: [vth], objective: Yield, .. }` with `MonteCarlo { draws: 400, seed: 11, vary: [cmp.offset normal sigma 0.01] }`; yield at the best candidate >= yield at `vth = 0.49`, and within `STATISTICAL_STANDARD_ERRORS * sqrt(p * (1 - p) / 400)` of `p = 0.8663855974622838` (`reference/nelder_mead.py` gives 0.8575 at `vth = 0.5023`, from 0.6875)
- [ ] If U3 is answered (b), `OPTIMUM` is replaced by the class the user names

**Tests**: integration: `crates/piperine-parity/tests/source_host/batches.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `test(parity): the optimum and the yield, closed form`

---

#### T47: Part VIII names the loops

**What**: The names of the five run keys are written in one place, Appendix C's list of run keys (where the run keys are listed today, and where `host-analyses` adds its own), one row each; `docs/spec/part_viii_host.md`: the session options row names the loops and cites that list; §23.1 rule 5 gains the sentence on a non-structural value; the sketches become `project.monte_carlo(...)` and `project.optimize(...)`.
**Where**: `docs/spec/part_viii_host.md`
**Also edits**: `docs/spec/appendix_c_implementation.md`, `crates/piperine-repository-guards/tests/documentation/batches.rs`
**Depends on**: T21
**Requirement**: SMO-16
**Lane**: I documents
**Executor**: Sonnet

**Done when**:

- [ ] C57 (SMO-16, The documents AC 3): `batches::smo16_ac3_appendix_c_lists_the_five_run_keys` passes (`guards-documentation`)
- [ ] Design, "Changes to docs/spec and the Book", rows 1 to 5, and no other change of meaning
- [ ] The guard test of C57 is written in `documentation/batches.rs`
- [ ] A text change of the spec: listed in the handback for the user, and the Spec artifact is republished at T58

**Tests**: guard: `crates/piperine-repository-guards/tests/documentation/batches.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `docs(spec): the host loops and their run keys`

---

#### T48: The ledgers

**What**: `GAPS.md`: H7 and L61 leave, H2 loses "more than one sweep axis", a new row refuses `method = "gradient"` (`P0010`, owner `gradients`); `.specs/STATE.md`: MD-18 amended (a value of a non-structural param never recompiles; each distinct structure compiles once), a new MD for the batch rule and the generator, the Q21 rename recorded; `ROADMAP.md`: this feature's row.
**Where**: `GAPS.md`
**Also edits**: `.specs/STATE.md`, `ROADMAP.md`, `crates/piperine-repository-guards/tests/documentation/batches.rs`
**Depends on**: T47
**Requirement**: SMO-16
**Lane**: I documents
**Executor**: Sonnet

**Done when**:

- [ ] C56 (SMO-16, The documents AC 2): `batches::smo16_ac2_gaps_lists_the_gradient_method_and_no_h7` passes (`guards-documentation`)
- [ ] The new MD takes the next free number of the day and carries the sentence of design "Tech Decisions"
- [ ] The guard test of C56 is added to `documentation/batches.rs`

**Tests**: guard: `crates/piperine-repository-guards/tests/documentation/batches.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `docs: the ledgers after sweeps and monte carlo`

---

#### T49: The Book's three loops

**What**: In the Book's host chapter, after "A sweep you write yourself": the same sweep as a `sweeps` key with a second axis, the divider's Monte Carlo with its yield, the sizing of `size_rc`; each as a Rust, a Python and a command-line listing, each with a row of `inventory.tsv` and held by `tests/book/host.rs`.
**Where**: `docs/book/content.html`
**Also edits**: `tests/book/host.rs`, `tests/book/inventory.tsv`, `crates/piperine-python/tests/test_book.py` if it lists the chapter's Python listings
**Depends on**: T21
**Requirement**: SMO-16
**Lane**: I documents
**Executor**: Sonnet

**Done when**:

- [ ] C55 (SMO-16, The documents AC 1): `host::smo16_ac1_the_three_loops_are_listed_and_run` passes (`book`)
- [ ] Didactic: the hand-written loop stays and the new section says in one paragraph what the key saves; the cost of a structural param and the default of `jobs` (U1) are one sentence each
- [ ] Nine listings, nine rows (`runs`), held by `host::smo16_ac1_the_three_loops_are_listed_and_run` through the `sweep` scenario's pattern in `tests/book/host.rs`
- [ ] `python3 docs/book/build.py` is run by the merge lane, not here
- [ ] The user's Book review at T58 is the gate of this text (the user's rule gives the Book to Fable; this section is Sonnet's under Opus review, flagged in the handback)

**Tests**: integration: `tests/book/host.rs`
**Gate**: none in the lane (no cargo); gated at T50
**Commit**: `docs(book): sweeps, monte carlo and sizing in the host chapter`

---

### Phase 3: merge and build

#### T50: Merge point 3: build and gate the lanes

**What**: Merge the nine lanes into the feature branch in the order A, B, C, D, E, F, G, H, I, build, and fix until every target the lanes touched is green; each fix is its own commit naming the task it repairs.
**Where**: `.specs/features/sweeps-montecarlo-optimization/tasks.md`
**Depends on**: T24, T26, T30, T34, T37, T41, T44, T46, T48, T49
**Requirement**: SMO-01 to SMO-16, SMO-21
**Lane**: merge
**Executor**: Sonnet

**Done when**:

- [ ] `**Build**` is green with zero warnings; `python3 docs/book/build.py` has run
- [ ] `cargo test -p piperine-api -p piperine-cli -p piperine-parity -p piperine-repository-guards`, `Run book` and `Run py` pass
- [ ] A test that fails is fixed in the code; an assertion or a pinned value is changed only when the oracle script gives another value, and the commit says which line of which script
- [ ] The two reference scripts are run (`python3 -B reference/draws.py`, `python3 -B reference/nelder_mead.py`) and their output matches what the tests pin
- [ ] design.md gains `run_yield` and any signature a lane had to change, with the reason
- [ ] T22 to T49 are marked done here with their commit hashes

**Tests**: every target of the lanes
**Gate**: Build; Run api-lib; Run api-host; Run api-memory; Run cli-commands; Run parity-host; Run guards-documentation; Run book; Run py
**Commit**: `docs(specs): merge point 3 of sweeps and monte carlo`

---

### Phase 4: verification, reviews and the gate

#### T51: Verify the engine and sweeps

**What**: An Opus verifier judges SMO-01 to SMO-03 and the engine (threads, order, window, cancel, structures).
**Where**: `.specs/features/sweeps-montecarlo-optimization/verification.md`
**Depends on**: T50
**Requirement**: SMO-01, SMO-02, SMO-03, SMO-07, SMO-19
**Lane**: verify
**Executor**: Opus

**Done when**:

- [ ] A section for these checks: C9, C11 to C22, C32, C63; for each, whether its test would fail if the claim were false, and one example nobody named, run
- [ ] Regressions against `main`: the output of every existing run of `crates/piperine-cli/tests/projects` and of the Book is unchanged
- [ ] A new silent value (a default, a fallback, a skipped point that is not reported) is a finding
- [ ] Each finding is closed by a commit of the lane that owns the file (Sonnet; Opus after three failed rounds on the same work) and re-judged; a find that predates the feature is reported, not fixed here

**Tests**: review: reruns the targets of its checks
**Gate**: Build; the Run lines of its checks
**Commit**: `docs(specs): verify the engine and sweeps`

---

#### T52: Verify the draws

**What**: An Opus verifier judges SMO-04 to SMO-08: the generator against `reference/draws.py` and the published vectors, reproducibility under threads, the yield, the memory bound.
**Where**: `.specs/features/sweeps-montecarlo-optimization/verification.md`
**Depends on**: T50
**Requirement**: SMO-04, SMO-05, SMO-06, SMO-07, SMO-08
**Lane**: verify
**Executor**: Opus

**Done when**:

- [ ] A section for these checks: C23 to C31, C33 to C38, C58, C59, C61, C62; for each, whether its test would fail if the claim were false, and one example nobody named, run
- [ ] Regressions against `main`: the output of every existing run of `crates/piperine-cli/tests/projects` and of the Book is unchanged
- [ ] A new silent value (a default, a fallback, a skipped point that is not reported) is a finding
- [ ] Each finding is closed by a commit of the lane that owns the file (Sonnet; Opus after three failed rounds on the same work) and re-judged; a find that predates the feature is reported, not fixed here

**Tests**: review: reruns the targets of its checks
**Gate**: Build; the Run lines of its checks
**Commit**: `docs(specs): verify the draws`

---

#### T53: Verify the search

**What**: An Opus verifier judges SMO-09 to SMO-15: the order of candidates, the boxes, the refusal of `gradient`, both closed forms.
**Where**: `.specs/features/sweeps-montecarlo-optimization/verification.md`
**Depends on**: T50
**Requirement**: SMO-09, SMO-10, SMO-11, SMO-12, SMO-13, SMO-14, SMO-15
**Lane**: verify
**Executor**: Opus

**Done when**:

- [ ] A section for these checks: C39 to C51, C60; for each, whether its test would fail if the claim were false, and one example nobody named, run
- [ ] Regressions against `main`: the output of every existing run of `crates/piperine-cli/tests/projects` and of the Book is unchanged
- [ ] A new silent value (a default, a fallback, a skipped point that is not reported) is a finding
- [ ] Each finding is closed by a commit of the lane that owns the file (Sonnet; Opus after three failed rounds on the same work) and re-judged; a find that predates the feature is reported, not fixed here

**Tests**: review: reruns the targets of its checks
**Gate**: Build; the Run lines of its checks
**Commit**: `docs(specs): verify the search`

---

#### T54: Verify the hosts and the documents

**What**: An Opus verifier judges the keys, the command line, the Python host against `host_surface.tsv`, and the documents.
**Where**: `.specs/features/sweeps-montecarlo-optimization/verification.md`
**Depends on**: T50
**Requirement**: SMO-02, SMO-16, SMO-21
**Lane**: verify
**Executor**: Opus

**Done when**:

- [ ] A section for these checks: C15, C29, C38, C49, C52 to C57; for each, whether its test would fail if the claim were false, and one example nobody named, run
- [ ] Regressions against `main`: the output of every existing run of `crates/piperine-cli/tests/projects` and of the Book is unchanged
- [ ] A new silent value (a default, a fallback, a skipped point that is not reported) is a finding
- [ ] Each finding is closed by a commit of the lane that owns the file (Sonnet; Opus after three failed rounds on the same work) and re-judged; a find that predates the feature is reported, not fixed here

**Tests**: review: reruns the targets of its checks
**Gate**: Build; the Run lines of its checks
**Commit**: `docs(specs): verify the hosts and the documents`

---

#### T55: Simplification review

**What**: An Opus reviewer reads the whole diff of the feature for the code rules: no free function, no macro, names in full words, one purpose per type, no god method, doc comments on every item, no `unwrap` on a user path, no special case where the engine's rule serves.
**Where**: `.specs/features/sweeps-montecarlo-optimization/verification.md`
**Depends on**: T51, T52, T53, T54
**Requirement**: SMO-01 to SMO-21
**Lane**: review
**Executor**: Opus

**Done when**:

- [ ] A section `Simplification` with its findings; each closed by a commit and re-read
- [ ] Every guard of `piperine-repository-guards` passes with no new allowance

**Tests**: review: `cargo test -p piperine-repository-guards`
**Gate**: Build; `cargo test -p piperine-repository-guards`
**Commit**: `docs(specs): simplification review of sweeps`

---

#### T56: Correctness review

**What**: A second Opus reviewer, who wrote and verified none of it, hunts defects in the whole diff: data races and ordering in `BatchRunner`, the window's bound, a cancel that loses a finished point, a draw that depends on anything but seed, index and label, a rank that prefers an infeasible candidate, a `where` box read wrong, a structural value that reuses the wrong design.
**Where**: `.specs/features/sweeps-montecarlo-optimization/verification.md`
**Depends on**: T55
**Requirement**: SMO-01 to SMO-21
**Lane**: review
**Executor**: Opus

**Done when**:

- [ ] A section `Correctness` with its findings, each with a failing example; each closed by a commit with its test and re-judged
- [ ] No Fable phase: this review ends the reviews

**Tests**: review: a failing test per finding
**Gate**: Build; the Run lines of the findings' targets
**Commit**: `docs(specs): correctness review of sweeps`

---

#### T57: The full gate, once

**What**: Run the feature's one full gate in its three stages, none twice: the `**Build**` line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace` once (ngspice on `PATH`); the buck stage of that README; then `Run py` and `check_proofs.py`.
**Where**: `.specs/features/sweeps-montecarlo-optimization/proofs.md`
**Depends on**: T56
**Requirement**: SMO-01 to SMO-21
**Lane**: gate
**Executor**: Sonnet

**Done when**:

- [ ] The three stages are green; a rerun is of the failed targets only
- [ ] `python3 ~/.claude/skills/tlc-spec-driven/scripts/check_proofs.py sweeps-montecarlo-optimization` writes `proofs.md` with the 63 checks green at `HEAD`
- [ ] Run inside `systemd-run --user --scope -p MemoryMax=14G -p MemorySwapMax=0`, `nice`, `CPUQuota=300%`

**Tests**: the full gate
**Gate**: the full gate (CLAUDE.md, three stages)
**Commit**: `docs(specs): the proofs of sweeps and monte carlo`

---

#### T58: The Book and Spec artifacts, and the user's Book review

**What**: Republish the Book and the Spec artifacts (slugs in the orchestrator's memory `docs-artifact-slugs`) from the built documents, and stop for the user's review of the new Book section before the merge.
**Where**: `.specs/features/sweeps-montecarlo-optimization/verification.md`
**Depends on**: T57
**Requirement**: SMO-16
**Lane**: gate
**Executor**: Orchestrator

**Done when**:

- [ ] Both artifacts show the head's text
- [ ] The user's answer is recorded in a section `Book review`; a change asked is a commit, then `Run book` again

**Tests**: the user's review
**Gate**: Run book
**Commit**: `docs(specs): the book review of sweeps and monte carlo`

---

#### T59: Close the feature

**What**: `validate_verification.py` exits 0; `.specs/STATE.md` records the close; the branch is merged into `main` and pushed; the worktrees are removed after their branches are pushed.
**Where**: `.specs/STATE.md`
**Depends on**: T58
**Requirement**: SMO-01 to SMO-21
**Lane**: gate
**Executor**: Orchestrator

**Done when**:

- [ ] `python3 ~/.claude/skills/tlc-spec-driven/scripts/validate_verification.py sweeps-montecarlo-optimization` exits 0
- [ ] spec.md's traceability table says `Done` for the 21 requirements
- [ ] `gradients` and `host-iii` are told, in their spec's "Relies on", what this feature left them: `Method::Gradient`, `RunSink::row` and `progress`, `Session: Send`, `run_until`

**Tests**: the gate of validate_verification
**Gate**: validate_verification.py
**Commit**: `docs(specs): close sweeps-montecarlo-optimization`

---

## Checks

One check per acceptance criterion of spec.md, in the spec's order, then one per edge case. A `run` proof names the line the target prints when the test passes; the task that writes the test gives it that name.

**C1** - The host's types are `Project`, `Verdict`, `RecordField` and `Held`; no `pub` item of `crates/piperine-api/src` has a name that starts with `Api`. (SMO-20, The host core AC 1)
Proof: run guards-naming | test smo20_ac1_no_public_item_of_the_host_keeps_the_api_prefix ... ok

**C2** - `CompiledDesign::build` of `examples/rc`'s `step` run gives a value that is `Send + Sync` (a compile-time assertion) and whose `top()` is the run's top. (SMO-17, The host core AC 2)
Proof: run api-session | test compiled_design::smo17_ac2_a_built_design_is_send_and_sync ... ok

**C3** - After `build`, three calls of `session` leave the cache directory with the entries it had and call the `compiling` closure 0 times. (SMO-17, The host core AC 3)
Proof: run api-session | test compiled_design::smo17_ac3_a_second_session_calls_no_rustc ... ok

**C4** - Eight sessions of one design, run on eight threads at once, each give a table and a list of records equal to those of `Session::open` run alone. (SMO-17, The host core AC 4)
Proof: run api-session | test compiled_design::smo17_ac4_eight_sessions_on_eight_threads_give_the_table_of_one ... ok

**C5** - `session` given a request with another `bench`, `top`, `print` or structural value is `P0010` and its message names that key. (SMO-17, The host core AC 5)
Proof: run api-session | test compiled_design::smo17_ac5_another_top_print_or_structure_is_p0010 ... ok

**C6** - `Session::open` and `CompiledDesign::build` followed by `session` give equal tables for the same request. (SMO-17, The host core AC 6)
Proof: run api-session | test compiled_design::smo17_ac6_open_is_build_then_session ... ok

**C7** - `Session::run(&mut sink)` hands a sink that borrows a local list each record of the run, in the order the records file has them, and the list is readable after the call with no `Rc`. (SMO-18, The host core AC 7)
Proof: run api-session | test run_sink::smo18_ac7_a_borrowed_sink_sees_each_record_in_order ... ok

**C8** - A sink that cancels the request's token at its first record makes the transient return `Failure::Cancelled`, and it has received fewer records than the full run writes. (SMO-19, The host core AC 8)
Proof: run api-session | test cancel::smo19_ac8_a_cancelled_transient_ends_between_two_steps ... ok

**C9** - With `jobs = 1`, a `BatchSink` that cancels the batch's token at point 2 of 6 has seen the indices 0, 1, 2 and no other when the batch returns `Failure::Cancelled`. (SMO-19, The host core AC 9)
Proof: run api-host | test batch_engine::smo19_ac9_a_cancelled_batch_delivers_its_finished_points_first ... ok

**C10** - Every item phase 0 adds or renames has a row of `host_surface.tsv`, bound to its Python member or an exception with its reason. (SMO-20, The host core AC 10)
Proof: run py | test_host_surface.py::test_the_checked_in_table_covers_the_installed_host_surface PASSED

**C11** - `batch_family` swept over `r1.r = 1e3, 2e3` then `c1.c = 1e-9, 2e-9` gives the columns `Top.r1.r`, `Top.c1.c` then the `ac` columns, and its families in the order (1e3, 1e-9), (1e3, 2e-9), (2e3, 1e-9), (2e3, 2e-9), each equal bit for bit to the run alone with those `params`. (SMO-01, Sweeps over several axes AC 1)
Proof: run api-host | test batch_sweep::smo01_ac1_two_axes_give_the_product_outermost_first ... ok

**C12** - A `dc` run of `batch_divider` that sweeps the source and has `sweeps` over `r1.r` gives the column `Top.r1.r` first and the `dc` swept column second, the `dc` sweep repeated inside each value of `r1.r`. (SMO-01, Sweeps over several axes AC 2)
Proof: run api-host | test batch_sweep::smo01_ac2_the_dc_sweep_is_the_innermost_axis ... ok

**C13** - `values = [4e3, 1e3, 2e3]` gives the families in that order; `sections = [3, 2]` on `batch_ladder`, given as `HostValue::Integer`, gives the row of 3 sections then the row of 2. (SMO-01, Sweeps over several axes AC 3)
Proof: run api-host | test batch_sweep::smo01_ac3_values_are_taken_in_the_order_given ... ok

**C14** - `Log { from: 1e3, to: 1e5, points: 3 }` gives three values: the first is 1e3 and the last 1e5 bit for bit, the middle is 1e4 to 4 ULP. (SMO-01, Sweeps over several axes AC 4)
Proof: run api-lib | test batch::axis::tests::smo01_ac4_a_log_axis_is_even_in_the_logarithm ... ok

**C15** - `piperine run family --sweeps r1.r=1e3:3e3:1e3` prints three families (1000, 2000, 3000) whatever the `sweeps` key of the run says; `--sweeps r1.r=1e3,4e3` prints two. (SMO-02, Sweeps over several axes AC 5)
Proof: run cli-commands | test batches::smo02_ac5_sweeps_flags_replace_the_key ... ok

**C16** - An axis on `r9.r` fails with `E0801` naming `r9.r`, and the `BatchSink` has seen no point. (SMO-02, Sweeps over several axes AC 6)
Proof: run api-host | test batch_sweep::smo02_ac6_an_axis_of_no_param_is_e0801_before_any_point ... ok

**C17** - An empty `values`, `step = 0`, a `step` of the wrong sign, a `Log` with `from = 0` or `points = 0` each fail with `P0010` naming the axis's param. (SMO-02, Sweeps over several axes AC 7)
Proof: run api-lib | test batch::axis::tests::smo02_ac7_an_axis_with_no_point_is_p0010 ... ok

**C18** - `batch_size_rc` swept over `r = 50, 2e3` hands the sink point 0 with an `E0802` failure and point 1 with its table; the returned table has the rows of `r = 2e3` only. (SMO-02, Sweeps over several axes AC 8)
Proof: run api-host | test batch_sweep::smo02_ac8_a_point_failing_where_is_skipped_with_e0802 ... ok

**C19** - `batch_stall` swept over `gain = -1, 1, -1` hands the sink three points: 0 and 2 with a table, 1 with a `Failure::Solver`; the table has the rows of points 0 and 2. (SMO-02, Sweeps over several axes AC 9)
Proof: run api-host | test batch_engine::smo02_ac9_a_failed_point_is_handed_over_and_the_batch_goes_on ... ok

**C20** - A sweep of `batch_family` over four values of `r1.r` leaves the cache directory with the one entry the build made. (SMO-03, Sweeps over several axes AC 10)
Proof: run api-host | test batch_engine::smo03_ac10_a_value_axis_builds_nothing ... ok

**C21** - A sweep of `batch_ladder` over `sections = 2, 3, 3, 4` (the base has 2) crossed with `r = 1e3, 2e3` runs 8 points and leaves 3 entries in a cache directory that was empty before the build. (SMO-03, Sweeps over several axes AC 11)
Proof: run api-host | test batch_engine::smo03_ac11_each_distinct_structure_builds_once ... ok

**C22** - A point whose table has the columns `a, b` after a first point with `a, c` is a `P0010` failure whose message has both lists, and adds no row. (SMO-03, Sweeps over several axes AC 12)
Proof: run api-lib | test batch::sweep::tests::smo03_ac12_a_point_with_other_columns_fails_with_p0010 ... ok

**C23** - `draws = 10` gives a report of 10 draws with the indices 0 to 9 and a table of 10 rows. (SMO-04, Monte Carlo AC 1)
Proof: run api-host | test batch_monte_carlo::smo04_ac1_one_row_per_draw ... ok

**C24** - Seed 7, draw 0, label `Top.r1.r`, mean 1000: `Relative(0.01)` and `Absolute(10.0)` both give `f64::from_bits(0x408fa056147ee550)` (1012.0420312799197). (SMO-04, Monte Carlo AC 2)
Proof: run api-lib | test batch::vary::tests::smo04_ac2_a_normal_draw_is_mean_plus_sigma_times_the_deviate ... ok

**C25** - Seed 7, draw 0, label `Top.r1.r`: `Uniform { lo: 900, hi: 1100 }` and `UniformAround { Relative(0.1) }` on a mean of 1000 both give `f64::from_bits(0x4090d49877372de7)` (1077.1488922712103). (SMO-04, Monte Carlo AC 3)
Proof: run api-lib | test batch::vary::tests::smo04_ac3_a_uniform_draw_is_inside_its_bounds ... ok

**C26** - `Resistor::r`, normal, `rel = 0.01`, global, seed 7: in draw 0 `Top.r1.r` and `Top.r2.r` are both `f64::from_bits(0x408efc8ef16692f7)` (991.569796372757). (SMO-04, Monte Carlo AC 4)
Proof: run api-host | test batch_monte_carlo::smo04_ac4_a_global_entry_gives_every_instance_the_same_deviate ... ok

**C27** - The same entry per instance: in draw 0 `Top.r1.r` is `f64::from_bits(0x408fa056147ee550)` and `Top.r2.r` is `f64::from_bits(0x408f2ae04e440ed8)` (997.3595242802648). (SMO-04, Monte Carlo AC 5)
Proof: run api-host | test batch_monte_carlo::smo04_ac5_an_instance_entry_draws_once_per_instance ... ok

**C28** - `r9.r` and `Coil::l` are `E0801` naming the entry; `Resistor::r` given beside `r1.r` is `P0010` naming `Top.r1.r`; no point reaches the sink. (SMO-05, Monte Carlo AC 6)
Proof: run api-host | test batch_monte_carlo::smo05_ac6_an_unknown_param_module_or_a_duplicate_is_refused ... ok

**C29** - `draws = 0`, `draws = 1.5`, `rel = -0.1`, `lo = 2, hi = 1`, `dist = "gamma"`, `mc` with no `vary` and `vary` with no `mc` are each `P0010` at the key's span. (SMO-05, Monte Carlo AC 7)
Proof: run api-host | test batch_keys::smo05_ac7_bad_draws_spread_or_bounds_are_p0010 ... ok

**C30** - The 64-draw report of `batch_divider` with `jobs = 1` equals the report with `jobs = 8` and the report of a second run with `jobs = 8`, every `f64` compared by its bits. (SMO-06, Monte Carlo AC 8)
Proof: run api-host | test batch_monte_carlo::smo06_ac8_one_thread_and_eight_give_the_same_report ... ok

**C31** - The values of `Top.r1.r` over 16 draws are the same bits when `vary` holds `r1.r` alone, `r1.r` then `r2.r`, and `r2.r` then `r1.r`. (SMO-06, Monte Carlo AC 9)
Proof: run api-host | test batch_monte_carlo::smo06_ac9_adding_a_param_moves_no_other_draw ... ok

**C32** - With `jobs = 8`, the 24 points of a sweep reach the sink with the indices 0, 1, .., 23 in that order. (SMO-07, Monte Carlo AC 10)
Proof: run api-host | test batch_engine::smo07_ac10_points_reach_the_sink_in_index_order ... ok

**C33** - `batch_stall` with `gain` uniform in [-1.5, 2.5], seed 7, 8 draws: every draw whose value is 0 or more has a `Failure::Solver`, every other has a result, and the yield is the second count over 8. (SMO-07, Monte Carlo AC 11)
Proof: run api-host | test batch_monte_carlo::smo07_ac11_a_failed_draw_is_reported_and_the_others_run ... ok

**C34** - `r1.r` normal with `sigma = 2000`, seed 7, 8 draws: the draws 3, 5 and 6 (values -601.9, -902.0, -3501.3) carry an `E0802` failure and the five others a result. (SMO-07, Monte Carlo AC 12)
Proof: run api-host | test batch_monte_carlo::smo07_ac12_a_draw_failing_where_is_not_simulated ... ok

**C35** - With `jobs = 4`, the peak live heap of 400 draws exceeds that of 100 draws by at most `300 * 1024` bytes. (SMO-07, Monte Carlo AC 13)
Proof: run api-memory | test batch::smo07_ac13_four_hundred_draws_hold_no_more_than_one_hundred ... ok

**C36** - Draw 0 of `batch_divider` gives the values `Top.r1.r`, `Top.r2.r`, the target `vout_margin` and the require `vout_window`; in every draw `vout_window` is `Pass` exactly when `vout_margin` is above 0; the table's columns are `draw`, the two params, `vout_margin`, `vout_window`. (SMO-08, Monte Carlo AC 14)
Proof: run api-host | test batch_monte_carlo::smo08_ac14_a_row_gives_values_margins_and_verdicts ... ok

**C37** - `yield_share` equals the number of draws for which `DrawOutcome::passed` holds over `draws`; with `constraints = ["vout_margin"]` a draw with a negative margin does not pass. (SMO-08, Monte Carlo AC 15)
Proof: run api-host | test batch_monte_carlo::smo08_ac15_the_yield_is_the_share_of_passing_draws ... ok

**C38** - `piperine test yield` exits 1, prints `FAIL` and a line `yield: <share> % (<n> of 64 draws)` when a draw fails `vout_window`; with `rel = 1e-6` it exits 0 and prints `yield: 100 % (64 of 64 draws)`. (SMO-08, Monte Carlo AC 16)
Proof: run cli-commands | test batches::smo08_ac16_test_fails_a_monte_carlo_with_a_failing_draw ... ok

**C39** - On `batch_size_rc`, objective `bw_margin`, constraint `area_margin`: at the best candidate `area_margin` is at or above 0 and `bw_margin` is above 0 (it is -0.9497 at the start). (SMO-09, Optimization AC 1)
Proof: run api-host | test batch_optimize::smo09_ac1_the_best_candidate_is_feasible_and_better_than_the_start ... ok

**C40** - The margins 0.5 and -0.25 combine to -0.25 under `WorstMargin` and to 0.25 under `Sum`. (SMO-09, Optimization AC 2)
Proof: run api-lib | test batch::optimize::tests::smo09_ac2_sum_adds_the_objective_margins ... ok

**C41** - Every candidate the sink sees on `batch_size_rc` has `r` in [100, 1e5] and `c` in [1e-12, 1e-8], also from a start at `r = 1e5`; `batch_stall`'s `drive`, which has no `where`, takes values on both sides of its start. (SMO-10, Optimization AC 3)
Proof: run api-host | test batch_optimize::smo10_ac3_no_candidate_leaves_the_box_of_its_where ... ok

**C42** - On `batch_gap` from `x = 0.39`: every candidate with `x` strictly between 0.4 and 0.6 reaches the sink with an `E0802` failure, at least one does, and `candidates` equals the number of points that carry a table. (SMO-10, Optimization AC 4)
Proof: run api-host | test batch_optimize::smo10_ac4_a_candidate_failing_where_is_never_simulated ... ok

**C43** - The report of `batch_size_rc` has `best` for `SizeRc.r` and `SizeRc.c`, `margins` for `bw_margin` then `area_margin`, `candidates` equal to the points that ran, and `Converged`; with `max_iterations = 3` it has `MaxIterations`. (SMO-11, Optimization AC 5)
Proof: run api-host | test batch_optimize::smo11_ac5_the_report_gives_best_margins_candidates_and_stop ... ok

**C44** - `objectives = ["speed"]` on `batch_size_rc` fails with `E0801` naming `speed` after exactly one point. (SMO-11, Optimization AC 6)
Proof: run api-host | test batch_optimize::smo11_ac6_an_unknown_target_is_e0801 ... ok

**C45** - `Method::Gradient` fails with `P0010` whose message has `gradients` and `nelder-mead`, and the sink has seen no point. (SMO-11, Optimization AC 7)
Proof: run api-host | test batch_optimize::smo11_ac7_method_gradient_is_refused_by_name ... ok

**C46** - An empty `vary`, an empty `objectives`, `vary = ["r", "r"]` and `vary = ["sections"]` on `batch_ladder` are each `P0010` naming the key or the param. (SMO-11, Optimization AC 8)
Proof: run api-host | test batch_optimize::smo11_ac8_no_vary_no_objective_a_duplicate_or_a_non_real_is_p0010 ... ok

**C47** - With `constraints = ["area_margin", "spare_margin"]` (`spare_margin` is -1 everywhere) the result is `Failure::Infeasible { constraint: "spare_margin", margin: -1.0, .. }`. (SMO-12, Optimization AC 9)
Proof: run api-host | test batch_optimize::smo12_ac9_no_feasible_candidate_names_the_worst_constraint ... ok

**C48** - Maximizing `push` on `batch_stall` (`push` is `gain`, runs fail at `gain >= 0`): at least one candidate carries a `Failure::Solver`, the batch ends with a report, and its best `gain` is below 0. (SMO-12, Optimization AC 10)
Proof: run api-host | test batch_optimize::smo12_ac10_a_candidate_whose_run_fails_ranks_below_one_that_ran ... ok

**C49** - `piperine run size_rc` prints as many lines starting `candidate ` as the report's `candidates` plus the candidates not simulated, the first for index 0 with `SizeRc.r = 2000`, then a line `best:` and a line `stopped: converged after`. (SMO-13, Optimization AC 11)
Proof: run cli-commands | test batches::smo13_ac11_one_line_per_candidate ... ok

**C50** - The best `r` and `c` of `batch_size_rc` agree with 1e4 and 1e-9 under `ToleranceContract::OPTIMUM`. (SMO-14, Optimization AC 12)
Proof: run parity-host | test batches::smo14_ac12_size_rc_reaches_its_closed_form_optimum ... ok

**C51** - On `batch_centre` (400 draws, seed 11, offset sigma 0.01) the best candidate's yield is at least the yield at `vth = 0.49` and within `STATISTICAL_STANDARD_ERRORS` standard errors of `erf(1.5 / sqrt(2))` = 0.8663855974622838; two candidates with the same `vth` have the same yield. (SMO-15, Yield optimization AC 1)
Proof: run parity-host | test batches::smo15_ac1_centring_raises_the_yield_to_its_closed_form ... ok

**C52** - `Project.sweep`, `monte_carlo` and `optimize` on the fixtures give the values the Rust tests pin: draw 0 of the divider is 1012.0420312799197 and 997.3595242802648, the sweep has its three families in order, the optimum has `stopped == "converged"`. (SMO-21, The Python host AC 1)
Proof: run py | test_batches.py::test_the_three_loops_return_what_rust_returns PASSED

**C53** - An `on_point` that cancels the `CancelToken` passed as `cancel=` makes the call raise `piperine.CancelledError` after `on_point` saw the points before it. (SMO-21, The Python host AC 2)
Proof: run py | test_batches.py::test_a_cancelled_batch_raises_cancelled_error PASSED

**C54** - An `on_point` that raises `KeyboardInterrupt` at point 2 makes the call raise `KeyboardInterrupt`, and no point after the running ones is delivered. (SMO-21, The Python host AC 3)
Proof: run py | test_batches.py::test_keyboard_interrupt_cancels_the_batch PASSED

**C55** - The Book's host chapter has a two-axis sweep, a Monte Carlo run and an optimization, each as a Rust, a Python and a command-line listing with a row of `inventory.tsv`, and each runs. (SMO-16, The documents AC 1)
Proof: run book | test host::smo16_ac1_the_three_loops_are_listed_and_run ... ok

**C56** - `GAPS.md` has no row H7 and no row L61, H2 does not say `more than one sweep axis`, a row names `method = "gradient"` with the owner `gradients`, and MD-18 in `.specs/STATE.md` says `each distinct structure compiles once`. (SMO-16, The documents AC 2)
Proof: run guards-documentation | test batches::smo16_ac2_gaps_lists_the_gradient_method_and_no_h7 ... ok

**C57** - `docs/spec/appendix_c_implementation.md` lists the run keys `sweeps`, `mc`, `vary`, `optimize` and `jobs`; `docs/spec/part_viii_host.md` cites that list in its session options row, has `project.monte_carlo(` and `project.optimize(`, and has no `pp.Optimize(` and no `sim.mc(`. (SMO-16, The documents AC 3)
Proof: run guards-documentation | test batches::smo16_ac3_appendix_c_lists_the_five_run_keys ... ok

**C58** - `sweeps` over `r2.r = 1e3, 2e3` with `mc` on `r1.r`: two reports in sweep order, and `Top.r1.r` has the same bits in draw k of both. (SMO-04, edge case 1)
Proof: run api-host | test batch_keys::smo04_edge_a_swept_monte_carlo_uses_the_same_deviates_at_every_point ... ok

**C59** - With `params` setting `r1.r = 2000` and `rel = 0.01`, draw 0 of seed 7 gives `Top.r1.r = f64::from_bits(0x409fa056147ee550)` (2024.0840625598394). (SMO-04, edge case 2)
Proof: run api-host | test batch_monte_carlo::smo04_edge_a_draw_is_around_the_value_params_gives ... ok

**C60** - `optimize` with `sweeps`, `optimize` with `mc` and no `objective = "yield"`, and `objective = "yield"` with no `mc` are each `P0010` naming the two keys. (SMO-11, edge case 3)
Proof: run api-host | test batch_keys::smo11_edge_optimize_with_sweeps_or_plain_mc_is_p0010 ... ok

**C61** - In the run of Monte Carlo AC 12 no drawn value equals a bound: the three draws below 0 keep their drawn values in `DrawOutcome::values`. (SMO-07, edge case 4)
Proof: run api-host | test batch_monte_carlo::smo07_edge_a_draw_outside_its_box_is_not_clipped ... ok

**C62** - `r1.r` uniform in [-2000, -1000], 8 draws: 8 failed draws, each `E0802`, and `yield_share == 0.0`. (SMO-08, edge case 5)
Proof: run api-host | test batch_monte_carlo::smo08_edge_every_draw_failing_where_gives_a_yield_of_zero ... ok

**C63** - The sweep of `batch_ladder` over `sections = 2, 3, 4` gives the same table with `jobs = 1` and `jobs = 4`, and 3 cache entries either way. (SMO-03, edge case 6)
Proof: run api-host | test batch_engine::smo03_edge_structural_points_give_the_same_table_with_one_job_and_four ... ok

---

## Handoff

**Dispatched:** none.
**Next:** the user answers U1 to U4 of spec.md and approves these tasks; then `validate_tasks.py sweeps-montecarlo-optimization --execute`, and T1, T2 and T4 open at once.
**Waiting on:** `spec-closure` (to its end) and `spice-models` merged into `main`.
