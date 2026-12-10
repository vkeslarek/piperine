# Test Suite Speed Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, verification).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/test-suite-speed/design.md`
**Status**: Approved
**Approved**: 2026-12-10 - user: "coloca um Fable para analisar os testes. Precisamos de um conjunto de testes de cobertura que seja expressivo mas que rode muito mais rápido que isso. Só parando um teste hoje é tapa buracos, precisa rever, eliminar testes, substituir testes que não fazem mais sentido existir, mergear testes e desabilitar os super pesados. Da análise, já faz essa alteração dos testes pq senão cada feature vai demorar 2 dias para fechar, sendo 1 dia inteiro só de gate! Ridículo, fora do normal isso!"
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-parity --test buck_whole --test buck_dpwm --test buck_control --test buck_boundary --test buck_power --test buck_supervisor --test buck_closed_loop --no-run`; `cargo test -p piperine-api --test buck_long --test buck_accuracy --test digital_bench --test digital_bench_heap --no-run`; `cargo test -p piperine-cli --test buck --test book_buck --no-run`; `cargo test -p piperine --test buck_scenarios --test book_buck --no-run`; `cargo test -p piperine-numbers --test floats_exhaustive --no-run`
**Run harness**: `cargo test -p piperine-parity --test harness`
**Run compile**: `cargo test -p piperine-transpile --test compile`
**Run suite**: `cargo test -p piperine-repository-guards --test suite`
**Run worklists**: `cargo test -p piperine-repository-guards --test worklists`
**Run floats**: `cargo test -p piperine-numbers --test floats`
**Run fusion**: `cargo test -p piperine-parity --test fusion`
**Run carriers**: `cargo test -p piperine-parity --test source_carriers`
**Run heap**: `cargo test -p piperine-heap-fixtures --lib`
**Run benchlib**: `cargo test -p piperine-parity --test parity bench_library::`
**Run gatetext**: `grep -q 'has three stages, none run twice' CLAUDE.md && grep -q 'there is no separate parity stage' CLAUDE.md && (! grep -q 'piperine-parity --nocapture' CLAUDE.md) && echo GATE HAS THREE STAGES`
**Run profile**: `(for crate in language ir plan transpile project api language-fixtures ir-fixtures; do grep -A1 "^\[profile.dev.package.piperine-$crate\]" Cargo.toml | grep -qx 'opt-level = 2' || exit 1; done) && echo FRONT END IS OPTIMIZED`
**Run nouser**: `(! git grep -nE 'Settings::resolve\(&\|name\| std::env::var\(name\)\.ok\(\)\)' -- crates/piperine-parity/src) && echo NO TEST SETTINGS FROM THE BARE ENVIRONMENT`
**Run ngspice**: `(env -u PIPERINE_NGSPICE PATH=/nonexistent "$(ls -t "${CARGO_TARGET_DIR:-target}"/debug/build/piperine-parity/*/out/parity-* | grep -v '\.d$' | head -1)" op::diode_rs 2>&1 | grep -q 'ngspice not found') && echo MISSING NGSPICE FAILS`
**Run readme**: `grep -q 'for case in fsm pipeline100 flops1000' examples/buck/README.md && echo DP-P6.4 HAS ITS COMMAND`
**Run coverage**: `python3 .specs/features/test-suite-speed/coverage_check.py && echo COVERAGE LEDGER COMPLETE`
**Run ledger**: `cargo test -p piperine-repository-guards --test proof_ledger`
**Run frozen**: `test -z "$(git diff 8d1e3b9ae --stat -- crates/piperine-parity/src/contract.rs tests/fixtures tests/e2e/twins)" && echo NO TOLERANCE AND NO GOLDEN MOVED`

Every cargo command runs with `CARGO_TARGET_DIR=/var/tmp/piperine-target-tests TMPDIR=/var/tmp/piperine-tmp-tests CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`. Assumptions A1 to A7 of spec.md are AFK decisions of 2026-12-10 for the user's review.

Rules of every task: no assertion that stays is weakened; no tolerance, golden or frozen corpus moves; a `#[test]` that leaves its file or name gets a row in `coverage.tsv`; a proof of another feature that names a moved test is repointed by a map under `repoints/`; census re-pins are their own `test(guards)` commit; one commit per task, checked by `check_commit.py --message`, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec. Guidelines found: `CLAUDE.md` ("Build and test", "Tests", "Code rules"), the guards crate.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Test compile cache (`piperine-parity/src/compile_cache.rs`) | integration | every AC of TSS-02 that names a generation has a test on a planted base directory | `crates/piperine-parity/tests/harness/` | `Run harness` |
| Transpile cache entry | integration | TSS-02 AC 7 by a test that builds with a warning and reads the hit | `crates/piperine-transpile/tests/compile/` | `Run compile` |
| Moved, merged and threaded tests | the tests themselves | every assertion they held | their targets | the target's `cargo test` |
| Guards, manifests, documents | guards | the registry, the README lines, the census | `crates/piperine-repository-guards/` | `cargo test -p piperine-repository-guards` |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | a task inside one crate | the `**Build**` line; `cargo test -p <crate> --test <target>` of each target touched |
| Guards | a `test(guards)` task | `cargo test -p piperine-repository-guards` |
| Full | T11, once | the `**Build**` line, `cargo test --workspace`, the four buck lines of `examples/buck/README.md` |

---

## Execution Plan

Phases are ordered and run sequentially.

### Phase 1: The compile cache

```
T1 → T2 → T3 → T4
```

### Phase 2: Speed of what runs

```
T5 → T6 → T7
```

### Phase 3: Guards, documents, close

```
T8 → T9 → T10 → T11
```

---

## Task Breakdown

### T1: Specify, design, open the ledger

**What**: Write spec.md, design.md with the measured profile of the base commit, this file, and `coverage.tsv` with `coverage_check.py`.
**Where**: `.specs/features/test-suite-speed/`
**Depends on**: None
**Reuses**: `.specs/features/interpreter-removal/coverage_check.py`
**Requirement**: TSS-05

**Done when**:

- [x] `validate_spec.py` and `validate_tasks.py` exit 0
- [x] `coverage_check.py` exits 0 on the base tree

**Tests**: none
**Gate**: Quick

**Commit**: `docs(specs): specify test-suite-speed, the profile and the ledger`

---

### T2: The test compile cache is kept between runs

**What**: `CompileCache` is `<target directory>/piperine-compile-cache/generation-<n>`, found by `CACHEDIR.TAG`, held by a shared file lock, bounded at 16 GiB; `FreshCache::seeded()` for a test that must see a build.
**Where**: `crates/piperine-parity/src/compile_cache.rs`, `tests/harness/harness.rs`
**Depends on**: T1
**Reuses**: `Cache` of `piperine-transpile` (staging and rename)
**Requirement**: TSS-02

**Done when**:

- [x] the seven generation tests of `harness` pass
- [x] the four per-process tests have `replaced` rows; repoint map `test-suite-speed-T2.tsv`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(parity): the test compile cache is kept between runs`

---

### T3: A cache hit reports the warnings of its build

**What**: `rustc`'s stderr of a design's build is kept in `<entry>/warnings`; a compile that finds its library reports that text.
**Where**: `crates/piperine-transpile/src/cache.rs`, `transpiler.rs`, `compiled.rs`, `tests/compile/compile.rs` (the new test; the no-warning test builds on a `FreshCache`)
**Depends on**: T2
**Reuses**: `CacheEntry`
**Requirement**: TSS-02

**Done when**:

- [x] `a_hit_reports_the_warnings_of_the_build_that_made_the_entry` passes

**Tests**: integration
**Gate**: Quick

**Commit**: `feat(transpile): a cache hit reports the warnings of its build`

---

### T4: Every test builds into the shared cache

**What**: `BuiltDesign::new`, `CompiledDevice::of_body`, `ParityProject`, `Bench` and the tests of transpile, parity, api, cli and the root that built into a directory of their own build into `CompileCache::shared()`; a test whose subject is a build uses `FreshCache::seeded()` or keeps its own directory. Nothing writes `~/.cache/piperine`.
**Where**: `crates/piperine-parity/src/{mixed_design,compiled,project,bench}.rs`, `crates/*/tests/**`, `tests/**`
**Depends on**: T3
**Reuses**: `CompileCache::settings`
**Requirement**: TSS-02

**Done when**:

- [x] the touched targets pass on an empty cache and on a warm one
- [x] `the_rust_bench_runs_loaded_modules` still sees a build (`Bench::load_into` on a fresh cache)

**Tests**: integration
**Gate**: Quick

**Commit**: `test: every test builds into the shared compile cache`

---

### T5: The front end is optimized in a dev build

**What**: `opt-level = 2` in the dev profile for `piperine-language`, `-ir`, `-plan`, `-transpile`, `-project`, `-api`, `-language-fixtures`, `-ir-fixtures`; `opt-level = 3` for `piperine-numbers-fixtures`.
**Where**: `Cargo.toml`
**Depends on**: None
**Reuses**: the profile rows of the solver crates
**Requirement**: TSS-03

**Done when**:

- [x] `cargo test -p piperine-language` passes; the targets' times are in design.md

**Tests**: none
**Gate**: Quick

**Commit**: `build: the front end is optimized in a dev build`

---

### T6: Corpus loops run on every thread; one duplicate leaves

**What**: The fusion corpus tests and the f16 pair test run their cases on every thread, same cases and assertions; `every_exclusion_design_runs_the_same_fused_and_unfused` (ten cases of the corpus test) is removed; the sparse-array bound starts its clock after the build; the three heap-counter tests are one.
**Where**: `crates/piperine-parity/tests/fusion/`, `tests/source_carriers/carrier_arrays.rs`, `crates/piperine-numbers/tests/floats/half.rs`, `crates/piperine-heap-fixtures/src/lib.rs`
**Depends on**: T5
**Reuses**: `std::thread::scope`
**Requirement**: TSS-04

**Done when**:

- [x] `fusion`, `floats`, `source_carriers` and the heap fixture pass
- [x] ledger rows `merged`; repoint map `test-suite-speed-T6.tsv`

**Tests**: integration
**Gate**: Quick

**Commit**: `test: corpus loops run on every thread, one duplicate leaves`

---

### T7: The heaviest tests run by name

**What**: `every_f16_transcendental_is_correctly_rounded_over_all_inputs` moves to the on-demand target `floats_exhaustive` (its oracle to `piperine-numbers-fixtures`, a one-in-61 sample stays in `floats`); `buck_accuracy.rs` and `power_stage_bench.rs` of `piperine-api` move to the on-demand target `buck_accuracy`. The registry and the README's "On demand" section follow: the commands of every on-demand target, the compile cache, the one line that re-proves DP-P6.4.
**Where**: `crates/piperine-numbers/`, `crates/piperine-numbers-fixtures/src/half_oracle.rs`, `crates/piperine-api/tests/`, `suite_hygiene.rs`, `examples/buck/README.md`
**Depends on**: T6
**Reuses**: `ON_DEMAND_TARGETS`
**Requirement**: TSS-04

**Done when**:

- [x] `floats` passes; both on-demand targets compile by the README's `--no-run` lines
- [x] ledger rows `on-demand`; repoint map `test-suite-speed-T7.tsv`

**Tests**: integration
**Gate**: Quick

**Commit**: `test: the exhaustive f16 check and the buck accuracy run by name`

---

### T8: A verdict row stays valid when its test becomes cited

**What**: `every_unnamed_test_has_exactly_one_verdict` reports a row as stale only when no source defines its test.
**Where**: `crates/piperine-repository-guards/src/unnamed_tests.rs`, `tests/worklists.rs`
**Depends on**: None
**Reuses**: `UnnamedTests`
**Requirement**: TSS-06

**Done when**:

- [x] `worklists` passes with rows whose tests `proofs.md` names

**Tests**: integration
**Gate**: Guards

**Commit**: `test(guards): a verdict row stays valid when its test is cited`

---

### T9: Re-pin the guards, repoint the proofs

**What**: Apply the three repoint maps; re-pin exactly the census of `suite-report.md`, `uncited_tests.tsv` and the worklist of test-only items.
**Where**: `.specs/features/code-clarity/`, `crates/piperine-repository-guards/`, other features' `tasks*.md`
**Depends on**: T8
**Reuses**: `cargo run -p piperine-repository-guards --bin repoint`
**Requirement**: TSS-06

**Done when**:

- [x] `cargo test -p piperine-repository-guards` passes

**Tests**: none
**Gate**: Guards

**Commit**: `test(guards): re-pin the census and repoint the moved proofs`

---

### T10: The gate has three stages

**What**: The gate policy of `CLAUDE.md`: three stages, none run twice, no separate parity stage, the compile cache, the on-demand targets; the README's line on what the buck stage takes.
**Where**: `CLAUDE.md`
**Depends on**: T9
**Reuses**: the README's "On demand" block
**Requirement**: TSS-01

**Done when**:

- [x] `Run gatetext` prints its marker; the `boundaries` guard that reads `CLAUDE.md` passes

**Tests**: none
**Gate**: Guards

**Commit**: `docs: the full gate has three stages and a compile cache`

---

### T11: The gate, measured once

**What**: Run the three stages once, record the wall clock of each and the machine load in `## Handoff`, with the cold figure beside the warm one.
**Where**: `.specs/features/test-suite-speed/tasks.md`, `design.md`
**Depends on**: T10
**Reuses**: none
**Requirement**: TSS-01

**Done when**:

- [x] the three stages pass and their times are recorded

**Tests**: none
**Gate**: Full

**Commit**: `docs(specs): the gate of test-suite-speed, measured`

---

## Checks

One check per acceptance criterion of spec.md, in its order.

**C1** - The gate policy names three stages. (TSS-01 AC 1)
Proof: run gatetext | GATE HAS THREE STAGES

**C2** - The gate policy names no separate parity stage. (TSS-01 AC 2)
Proof: run gatetext | GATE HAS THREE STAGES

**C3** - A parity test fails naming ngspice when ngspice is missing. (TSS-01 AC 3)
Proof: run ngspice | MISSING NGSPICE FAILS

**C4** - The gate's recorded wall clock is 1200 s or less with a warm cache. (TSS-01 AC 4)
Proof: `grep -q '^\*\*Gate total (warm)\*\*: [0-9]* s (<= 1200)' .specs/features/test-suite-speed/tasks.md`

**C5** - The cache is one generation under the target directory for every executable. (TSS-02 AC 1)
Proof: run harness | test harness::two_calls_of_the_shared_cache_give_one_generation_under_the_target_directory ... ok

**C6** - A generation at or under the limit is used, and a second run finds it. (TSS-02 AC 2)
Proof: run harness | test harness::a_generation_at_the_limit_is_used ... ok
Proof: run harness | test harness::a_second_run_finds_the_generation_the_first_left ... ok

**C7** - A generation over the limit is left for the next one. (TSS-02 AC 3)
Proof: run harness | test harness::a_generation_over_the_limit_is_left_for_the_next_one_and_removed ... ok

**C8** - What no process holds is removed, and a stray entry of the base. (TSS-02 AC 4)
Proof: run harness | test harness::an_earlier_generation_nothing_holds_is_removed ... ok
Proof: run harness | test harness::an_entry_of_the_base_that_is_no_generation_is_removed ... ok

**C9** - A generation a process holds stays. (TSS-02 AC 5)
Proof: run harness | test harness::a_generation_a_process_holds_stays_when_another_opens_a_new_one ... ok

**C10** - The parity builders compile into the shared cache; the bench test still sees a build on a fresh one. (TSS-02 AC 6)
Proof: run benchlib | test bench_library::the_rust_bench_runs_loaded_modules ... ok

**C11** - A hit reports the warnings of the build that made the entry. (TSS-02 AC 7)
Proof: run compile | test compile::a_hit_reports_the_warnings_of_the_build_that_made_the_entry ... ok

**C12** - No parity builder resolves its cache from the bare environment. (TSS-02 AC 8)
Proof: run nouser | NO TEST SETTINGS FROM THE BARE ENVIRONMENT

**C13** - The front-end crates build at `opt-level = 2` in the dev profile. (TSS-03 AC 1)
Proof: run profile | FRONT END IS OPTIMIZED

**C14** - The sparse-array bound times the transient alone. (TSS-04 AC 1)
Proof: run carriers | test carrier_arrays::a_transient_with_an_array_no_analog_function_reads_stays_sparse ... ok

**C15** - Every `test = false` target is registered and compiled by a `--no-run` line. (TSS-04 AC 2)
Proof: run suite | test suite_hygiene::the_on_demand_targets_are_compiled_by_a_documented_command ... ok

**C16** - The README gives the command of every on-demand target. (TSS-04 AC 3)
Proof: run suite | test suite_hygiene::the_buck_readme_names_every_on_demand_target ... ok

**C17** - The corpus tests run on every thread and report what one thread reported. (TSS-04 AC 4)
Proof: run fusion | test differential::every_design_runs_the_same_fused_and_unfused ... ok
Proof: run fusion | test modes::every_design_runs_the_same_in_the_three_modes ... ok
Proof: run floats | test half::binary_f16_operations_are_correctly_rounded ... ok

**C18** - The README gives one command that re-proves DP-P6.4. (TSS-04 AC 5)
Proof: run readme | DP-P6.4 HAS ITS COMMAND

**C19** - Every test that left its file or name has a ledger row whose test exists. (TSS-05 AC 1, 2, 3)
Proof: run coverage | COVERAGE LEDGER COMPLETE

**C20** - The default run keeps a sample of the f16 transcendentals, and the merged heap test keeps its assertions. (TSS-05 AC 2)
Proof: run floats | test transcendental::every_f16_transcendental_is_correctly_rounded_over_one_input_in_61 ... ok
Proof: run heap | test tests::the_counter_counts_allocations_and_keeps_the_peak_of_live_bytes ... ok

**C21** - Every guard passes. (TSS-06 AC 1)
Proof: `cargo test -p piperine-repository-guards`

**C22** - A verdict row whose test a document names does not fail the guard. (TSS-06 AC 2)
Proof: run worklists | test every_unnamed_test_has_exactly_one_verdict ... ok

**C23** - Every proof of another feature names a test that exists. (TSS-06 AC 3)
Proof: run ledger | test every_proof_names_a_test_that_exists ... ok

**C24** - No tolerance, golden or frozen corpus changed. (Success Criteria)
Proof: run frozen | NO TOLERANCE AND NO GOLDEN MOVED

## Handoff

The feature's live state, written as it happens.

### The gate, measured (T11, 2026-12-10, `1ee54caf9`)

Run once, the three stages in order, pinned to cores 0, 1, 3 to 11 at nice 10 (11 threads; core 2 belongs to another lane's bench). The machine was not idle: two other lanes were building and testing, load average 4 to 16 during the run.

| Stage | Wall | Result | Before (suite reports of the last three features) |
| ----- | ---: | ------ | ------ |
| Build line with the five `--no-run` lines | 3 s (tree already built; 6.5 min from nothing) | 0 warnings, 0 errors | the same |
| `cargo test --workspace` | 508 s | 4 885 passed, 0 failed | 74 to 93 min |
| `cargo test -p piperine-parity -- --nocapture` | not a stage any more | - | 48 to 53 min |
| The four buck lines | 324 s | 110 passed, 0 failed | 19 to 31 min |

**Gate total (warm)**: 835 s (<= 1200)

Other measurements of the same tree, each made once:

- `cargo test --workspace` on an empty compile cache: 1 040 s, load 15 to 28 (cold total with the buck stage: about 23 min). The cache then held 8.5 GB, 8.7 GB after the buck stage.
- `cargo test --workspace` warm, load 3 to 14: 435 s. Slowest target 46 s (`piperine-transpile` `compile`).
- The buck stage with the buck designs not yet in the cache, load 5 to 10: 38 s + 76 s + 49 s + 196 s = 360 s.
- Serial sum of every test executable, same load for both: 4 349 s at the base commit, 1 542 s cold after the cache, the profile and the threads (design.md).

### What left the default run

| What | Count | Ledger fate |
| ---- | ----: | ----------- |
| Deleted as an exact duplicate (`report::every_exclusion_design_runs_the_same_fused_and_unfused`) | 1 | `merged` |
| Merged into one test (the three heap-counter tests) | 3 into 1 | `merged` |
| Replaced by tests of the new behaviour (the per-process cache folders, by seven tests over generations) | 4 by 7 | `replaced` |
| Moved to an on-demand target (`floats_exhaustive` 1, `buck_accuracy` 5) | 6 | `on-demand` |
| Added | 2 | `a_hit_reports_the_warnings_of_the_build_that_made_the_entry`, `every_f16_transcendental_is_correctly_rounded_over_one_input_in_61` |
| Shrunk (a circuit, a sweep or a transient made smaller) | 0 | - |

No tolerance, golden, twin or frozen corpus changed.

### Settled mid-build

- The tasks were implemented on one tree and measured there before the commits were split; each commit holds its task's files, and the gates named in the tasks ran on the whole tree (the cold and the warm workspace runs above), not once per commit.
- T2 and T3 swapped places (the cache before the warnings) so that `compile.rs` lands whole in one commit.
- The limit of a generation went from 5 GiB to 16 GiB when the first full run showed the suite builds 8.5 GB of libraries: at 5 GiB every run rolled the generation over and ran cold.
- The wall-clock bounds were not moved to an on-demand target (A4 as first written): only two enclosed a `rustc` build, the persistent cache removes it from one (`a_ram_read_port_of_65536_elements...`, whose claim includes the build), and the other starts its clock after the build.
- `Bench::load_into` is new and used by one test (`test_only_items.tsv` has its row).
- The branch was fast-forwarded to `main` `8d1e3b9ae` before the first commit; no merge commit exists because the branch had no commit of its own.
- Found and not touched: the user's `~/.cache/piperine` holds 19 GB (2 621 entries) the tests of `ParityProject` and `Bench` wrote there before this feature; `rm -rf ~/.cache/piperine` frees it.
- Not addressed: the timed proofs DP-P6.4 of `digital-performance` need a machine that runs nothing else; the command is in `examples/buck/README.md` ("On demand", the `for case in fsm pipeline100 flops1000` line). After it prints its three `PASS` lines, `check_proofs.py digital-performance` refreshes that feature's stale `proofs.md`.

**Dispatched:** none
**Walked:** none
