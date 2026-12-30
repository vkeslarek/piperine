# Interpreter Removal Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, check_proofs, the Verifier).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/interpreter-removal/design.md`
**Status**: Approved
**Approved**: 2026-12-10 - user: "Coloca a interpreter-removal logo depois dessa aqui e aproveita e faz um cleanup na API e remove o backend de todo canto... Vai ser sempre compilado. Pode passar um Fable e deixar pronto para tu engatilhar antes da spice models parte 1" (the user delegated the refine and the start; decisions A1 to A13 stay marked for the user's review; on 2026-12-10 the user also let the merge go ahead before the Book review: "O book eu reviso amanhã... Como é só documentação, não impede o merge ok?").
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run gone**: `(! git grep -nIi -e piperine-interpreter -e piperine_interpreter -- . ':!.specs') && test ! -e crates/piperine-interpreter && echo INTERPRETER CRATE GONE`
**Run surface**: `(! git grep -nE 'RuntimeSelection|SelectionError|SessionBuilt::Interpreted|FusionOff::Interpreter|enum Backend|BACKEND_VARIABLE|PIPERINE_BACKEND|struct Evaluated|Option<&dyn Derive>' -- crates src tests README.md .github) && echo NO BACKEND SURFACE`
**Run pysurface**: `(! git grep -nE '_Backend|class Backend\b|\.backend\b|"interpreted"|backend=' -- crates/piperine-python/python crates/piperine-python/src crates/piperine-python/tests/host_surface.tsv crates/piperine-python/tests/api_cases.tsv) && echo NO PYTHON BACKEND`
**Run booktext**: `(! grep -nE 'Two backends|--backend|PIPERINE_BACKEND|backend=|, backend |data-host-run="interp"|piperine-interpreter|RuntimeSelection|both backends|Both backends' docs/book/content.html) && echo BOOK HAS ONE PATH`
**Run docs**: `(! grep -nEi 'interpreter|two backends|both backends' CLAUDE.md ARCHITECTURE.md README.md) && grep -q 'always compiled' .specs/STATE.md && (! grep -qE 'interpreter is frozen|on both backends|two backends agree' GAPS.md) && echo DOCUMENTS HAVE ONE PATH`
**Run coverage**: `python3 .specs/features/interpreter-removal/coverage_check.py && echo COVERAGE LEDGER COMPLETE`
**Run twins**: `test "$(ls tests/e2e/twins/*.msl | grep -v devices.msl | wc -l)" = 23 && env -u PIPERINE_NGSPICE cargo test -p piperine-parity --test parity -- --nocapture 2>&1 | tee /dev/stderr | (! grep -qE '^test result: FAILED') && echo TWINS AGREE WITH NGSPICE`
Note on `Run twins`: with `ngspice` on `PATH` and `PIPERINE_NGSPICE` unset, every comparison is made: `Ngspice::from_environment` finds the binary or panics, so a missing ngspice fails the run. A `SKIP` line is not a sign of a skipped comparison here: six tests of the skip path (`Ngspice::new(NgspiceLookup::Skip)`, in `grid.rs`, `noise.rs`, `op.rs`, `tran.rs`) print one by design (verification, finding F1).
**Run boundaries**: `cargo test -p piperine-repository-guards --test boundaries`
**Run ledger**: `cargo test -p piperine-repository-guards --test proof_ledger`
**Run structure**: `cargo test -p piperine-repository-guards --test structure`
**Run apilib**: `cargo test -p piperine-api --lib`
**Run apisession**: `cargo test -p piperine-api --test session`
**Run apihost**: `cargo test -p piperine-api --test host`
**Run cli**: `cargo test -p piperine-cli --test commands`
**Run clibook**: `cargo test -p piperine-cli --test book`
**Run book**: `cargo test -p piperine --test book`
**Run plan**: `cargo test -p piperine-plan --test shape`
**Run transpile**: `cargo test -p piperine-transpile --test analog`
**Run compile**: `cargo test -p piperine-transpile --test compile`
**Run py**: `rm -f /var/tmp/piperine-interp-wheels/*.whl && CARGO_TARGET_DIR=/var/tmp/piperine-target-interp CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 /var/tmp/piperine-python-venv/bin/maturin build --profile dev --manifest-path /home/keslarek/Git/piperine-interp/crates/piperine-python/Cargo.toml --features python -o /var/tmp/piperine-interp-wheels && /var/tmp/piperine-python-venv/bin/pip install --force-reinstall --no-deps /var/tmp/piperine-interp-wheels/*.whl && cd /var/tmp && CARGO_TARGET_DIR=/var/tmp/piperine-target-interp CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 /var/tmp/piperine-python-venv/bin/pytest -v -p no:cacheprovider --ignore=/home/keslarek/Git/piperine-interp/crates/piperine-python/tests/test_setup.py /home/keslarek/Git/piperine-interp/crates/piperine-python/tests`
Note on `Run py`: the venv `/var/tmp/piperine-python-venv` holds `maturin` and `pytest`; T1 creates it if this machine has none.

**This feature executes on `main` after `digital-performance`.** The branch `feature/interpreter-removal-exec` is rebased onto `a8d764f45` (done, pushed). T1 re-took the paths of this file and of design.md at that tree: every named existing file exists; the files the tasks create are the only ones missing. Corrections made by T1: `src/walk.rs` of the interpreter holds 6 tests (the design said 5), 72 in all; `coverage.tsv` lists them and the 43 tests the design's Oracle coverage names outside the crate; the uses of the interpreter outside the crate are the ones of the design's table plus `piperine-transpile/tests/digital/fused_library.rs` (T-listed under the oracle table) and four comments naming the crate (`piperine-analog-solver/src/device/flow.rs:73`, `piperine-ir-fixtures/src/operators.rs:1`, `piperine-plan/src/lib.rs:3`, `piperine-api/src/backend.rs:10`, deleted or reworded with their tasks).

**Decisions A1 to A13** (spec.md, "Assumptions & Open Questions") are AFK decisions of 2026-12-10, approved by the orchestrator, for the user's review. If the user changes one: A2 (b) adds a rename task before T40; A3 (b) removes T21 and the header part of T37; A4 (b) adds an accepted-and-ignored arm to T30; A6 (b) stops the feature before T33.

Executors: Sonnet, except the tasks marked **Opus** (T8, T12, T27, T29, T30, T41): the bit-level `terms` tests, the parity harness on the compiled design, the derived params, the session, the type removal, the final gate. The verifier is Opus; after three verifier failures of a Sonnet task, Opus takes it.

Rules every task follows (repeated so a worker needs no other file):

- **Environment.** Every cargo command runs with `CARGO_TARGET_DIR=/var/tmp/piperine-target-interp CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, in the foreground, one at a time. Never `git stash`; never `git checkout -- .`.
- **Gate policy.** Per task: the `**Build**` line, `cargo test -p <crate>` for each crate the task touched, and what its `Gate` names. The full suite runs once, in T41.
- **No tolerance moves.** `crates/piperine-parity/src/contract.rs` loses the `backend` label of `Point` in T13 and nothing else, ever. A comparison that fails on the compiled design stops the task and is reported with its figures.
- **No assertion is weakened.** A test that ran on both keeps every assertion on the compiled design. A test is removed only when its subject is the interpreter, the choice of a backend, or the agreement of the two; the commit message names each removed test and says which of the three. A number that differs on the compiled design is a finding, never a re-pin.
- **The coverage ledger.** Every task that removes, moves or re-homes a `#[test]` writes its rows in `.specs/features/interpreter-removal/coverage.tsv` (`old<TAB>fate<TAB>new<TAB>note`; fates `moved`, `kept-compiled`, `removed: only subject`, `removed: differential`). A `moved` or `kept-compiled` row names a test that exists.
- **A moved test really moves.** It leaves `crates/piperine-interpreter` in the commit that adds it elsewhere, under the same function name where the target allows it.
- **Proofs follow.** A task that moves or removes a test writes `.specs/features/interpreter-removal/repoints/interpreter-removal-T<n>.tsv` (`replace <package>/<target>::<test> <package>/<target>::<test>`, `move`, or `retire <package>/<target>::<test> <reason>`) and runs `cargo run -p piperine-repository-guards --bin repoint <map>`; feature files and `retired.tsv` are never edited by hand. The rows this feature listed in `allowances/proof_ledger.tsv` are deleted by the task whose test lands.
- **Guard re-pins are their own commits.** The `test(guards)` task of a phase re-pins exactly: the after and difference tables of `.specs/features/code-clarity/suite-report.md` (the census), `uncited_tests.tsv`, the worklists, `data/parity_oracles.tsv`, `data/target_plan.tsv`. Between a code task and that task the guards crate may be red; every other gate is green.
- **Fail loud.** No refusal text names the interpreter, `--backend` or `interp`. No fallback is added.
- **Nothing a run computes changes.** Every table, record, diagnostic code and position, twin golden, parity result, buck target and Book value stays. What moves: the first line of `run` and `info` (T21), the `build` line (T29), four failure texts (T27, T29, T31).
- **Code rules.** No free function, tests included; one purpose per type; full words; a `///` on every new item; no `#[allow]`; no macro; no `unwrap()`/`expect()` on a path user input reaches.
- **The Book binds.** A Book edit lands with its inventory rows and the tests that hold it, in one commit. The feature ends with the Book artifact republished and the user's review (T42).
- One atomic commit per task, message as given, checked by `check_commit.py --message` first, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. No push and no publication without the orchestrator's go-ahead.

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec - confirm before Execute. Guidelines found: `CLAUDE.md` ("Build and test", "Tests", "Code rules"), the guards crate (`suite_hygiene`, `proof_ledger`, `suite_report`), `tests/book/inventory.tsv` and its guards, `crates/piperine-python/tests/host_surface.tsv`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Host library (`piperine-api/src`) | unit + integration | Every AC of IR-P2 and IR-P3 that names the Rust host has a test; every removed refusal text has no test left that names it | `crates/piperine-api/src/**` (`#[cfg(test)]`), `crates/piperine-api/tests/*/` | `cargo test -p piperine-api` |
| Command line | integration | IR-P2 AC 2, 3, 4, 6, 8 each by a test that runs the binary | `crates/piperine-cli/tests/commands/` | `cargo test -p piperine-cli` |
| Python host | integration (installed package) | IR-P2 AC 5, 7; the surface gate | `crates/piperine-python/tests/` | `Run py` |
| Plan, transpile | integration | Every moved test asserts the values it asserted before | `crates/piperine-plan/tests/shape/`, `crates/piperine-transpile/tests/{analog,compile}/` | `cargo test -p piperine-plan`, `cargo test -p piperine-transpile` |
| Parity harness | integration with ngspice | Every twin keeps its tests under the unchanged contract | `crates/piperine-parity/tests/` | `cargo test -p piperine-parity -- --nocapture` |
| Book | listing and claim tests | Every block and claim row matches | `tests/book/`, `crates/piperine-cli/tests/book.rs` | `cargo test -p piperine --test book`, `cargo test -p piperine-cli --test book` |
| Guards data, manifests, documents | none | build gate and the guards | `crates/piperine-repository-guards/`, `*.md`, `Cargo.toml` | `cargo test -p piperine-repository-guards` |

## Gate Check Commands

> Generated from codebase - confirm before Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | A task inside one crate | the `**Build**` line; `cargo test -p <crate>` of the crate touched |
| Full | A task that crosses crates or touches the Book | Quick for each crate touched, plus `cargo test -p piperine --test book` and `cargo test -p piperine-cli --test book` when the Book moved |
| Guards | A `test(guards)` task | `cargo test -p piperine-repository-guards` |
| Build | T41 | the `**Build**` line, the four `--no-run` lines of `examples/buck/README.md`, `cargo test --workspace`, `cargo test -p piperine-parity -- --nocapture` with ngspice, the buck targets by name, `Run py` |

---

## Execution Plan

Phases are ordered and run sequentially - each phase completes before the next begins, and tasks within a phase execute in order.

### Phase 1: Ground

```
T1 → T2
```

### Phase 2: The interpreter's tests move to the plan and the compiled modules

```
T3 → T4 → T5 → T6 → T7 → T8 → T9 → T10 → T11
```

### Phase 3: Parity runs on the compiled design

```
T12 → T13 → T14
```

### Phase 4: The host's tests leave the interpreter

```
T15 → T16 → T17 → T18 → T19
```

### Phase 5: The command line

```
T20 → T21 → T22 → T23
```

### Phase 6: The Python host

```
T24 → T25
```

### Phase 7: The host library

```
T26 → T27 → T28 → T29 → T30 → T31 → T32
```

### Phase 8: The crate leaves

```
T33 → T34
```

### Phase 9: Prose in the sources

```
T35 → T36
```

### Phase 10: Documents

```
T37 → T38 → T39 → T40
```

### Phase 11: Close

```
T41 → T42
```

---

## Task Breakdown

### T1: Rebase, re-take the tree, open the coverage ledger

**What**: Rebase the branch onto `main` once `digital-performance` is merged, re-take every path, line and test name of this file and of design.md, correct them, and create `coverage.tsv` with one row per `#[test]` of `crates/piperine-interpreter` (72) and per test the design's "Oracle coverage" names, fate column empty, plus `coverage_check.py`.
**Where**: `.specs/features/interpreter-removal/tasks.md`
**Depends on**: None
**Reuses**: design.md "Every use of the interpreter", "Oracle coverage"
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] `git grep -n piperine_interpreter -- crates` matches the uses table of design.md; a use the table lacks is added to it and to a task
- [x] `coverage.tsv` lists every test of `piperine-interpreter` and every test named in design.md; `coverage_check.py` (standard library, one class, no free function beyond `main`) fails on a row with an empty fate, on a `moved`/`kept-compiled` row whose new test no source file defines, and on a `#[test]` of `git show <base>:crates/piperine-interpreter` with no row
- [x] The venv of `Run py` exists and `maturin --version` answers
- [x] `validate_tasks.py interpreter-removal` exits 0

**Tests**: none
**Gate**: Quick

**Commit**: `docs(specs): re-take interpreter-removal on main; the coverage ledger`

---

### T2: Record the decision: a design is always compiled

**What**: Append the next free MD (MD-92 at the time of writing) to `.specs/STATE.md`: the interpreter crate and the choice of a backend are removed; a design is always compiled; derived params come from the compiled design; supersedes R1 of `codegen/context.md` and the interpreter sentences of MD-63 and MD-69 (each marked "superseded by" in place); status "AFK decision 2026-12-10, approved by the orchestrator, for the user's review". The text holds the words `always compiled`.
**Where**: `.specs/STATE.md`
**Depends on**: T1
**Reuses**: MD-91 as the form of an entry
**Requirement**: IR-11
**Executor**: Sonnet

**Done when**:

- [x] The entry exists with its scope, the three superseded sentences marked, and the user's request quoted
- [x] `cargo test -p piperine-repository-guards --test boundaries` passes (the state guards read this file)

**Tests**: none
**Gate**: Guards

**Commit**: `docs(specs): a design is always compiled, the decision record`

---

### T3: Move the shape tests to the plan

**What**: Move the twelve tests of `crates/piperine-interpreter/tests/interpreter/shape.rs` that read a shape without evaluating it to `crates/piperine-plan/tests/shape/body_shape.rs`, over `BodyPlan::build(body).shape()` and `View`, with the same expected values.
**Where**: `crates/piperine-plan/tests/shape/body_shape.rs`
**Depends on**: None (the phase before it is complete)
**Reuses**: `piperine-plan/tests/shape/operators_shape.rs`, `piperine_device_fixtures::shapes::View`, `piperine_ir_fixtures::devices::Devices`
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] Each moved test has its name and every expected value unchanged; none is left in the interpreter crate
- [x] The two tests that evaluate stay in the interpreter crate for T8
- [x] `coverage.tsv` rows are `moved`; the repoint map is applied
- [x] Gate passes: `cargo test -p piperine-plan`, `cargo test -p piperine-interpreter`; test count of the two crates together unchanged

**Tests**: integration
**Gate**: Quick

**Commit**: `test(plan): the shape of a body is asserted on the plan`

---

### T4: The netlist test binds a compiled supplier

**What**: Move `the_netlist_binds_whatever_supplies_the_modules` from `crates/piperine-plan/tests/circuit/shared.rs` to `crates/piperine-transpile/tests/compile/compiled.rs` over a supplier that wraps `Compiled` and withholds bodies; remove `the_interpreter_and_the_plan_crate_share_one_body_plan` (differential; held by `loaded_shapes_equal_the_plans_entry_by_entry`); delete `shared.rs` and the `piperine-interpreter` dev-dependency of `piperine-plan`.
**Where**: `crates/piperine-transpile/tests/compile/compiled.rs`
**Depends on**: T3
**Reuses**: `Modules for Compiled`, the `Supplier` of `shared.rs`
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] The moved test asserts the three bound instances, 7.5 V within 1e-9 and the one instance left when `Resistor` is withheld
- [x] `crates/piperine-plan/Cargo.toml` and the plan's row of `dependency_graph.rs` do not name the interpreter
- [x] `coverage.tsv` and the repoint map hold the two tests
- [x] Gate passes: `cargo test -p piperine-plan`, `cargo test -p piperine-transpile --test compile`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(transpile): the netlist binds a compiled supplier; the plan drops the interpreter`

---

### T5: The five bodies are built compiled only

**What**: Rename `tests/analog/backend_pair.rs` to `compiled_bodies.rs` (`Both` becomes `CompiledBodies`, the compiled half and its accessors), rename `differential.rs` to `compiled_functions.rs`, remove `every_core_function_gives_the_interpreters_bytes` (differential), keep `every_compiled_function_passes_verify_partials`, keep `a_non_finite_value_is_written_as_is` on the compiled module with the cells written by hand (`+inf` flow at 100 V; NaN for a NaN `is`), keep every name assertion of the generated-names test and run the partials verifier on its two bodies (renamed `msl_names_that_equal_generated_names_compile_and_pass_verify_partials`).
**Where**: `crates/piperine-transpile/tests/analog/compiled_functions.rs`
**Depends on**: T4
**Reuses**: `VerifyVerdict::of_partials`, `Bias::POINTS`
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] No file of `tests/analog/` imports `piperine_interpreter`; `residue.rs` uses `CompiledBodies` with its assertions untouched
- [x] The 13 functions are still counted by the partials test
- [x] `coverage.tsv` rows: one `removed: differential` naming what holds it (design.md), three `kept-compiled`
- [x] Gate passes: `cargo test -p piperine-transpile --test analog`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(transpile): the analog function tests run on the compiled bodies alone`

---

### T6: Move the limit tests onto the compiled diode

**What**: Move the three tests of `crates/piperine-interpreter/tests/interpreter/limit.rs` to `crates/piperine-transpile/tests/analog/limit_site.rs` over `CompiledBodies`, with the hand-written `pnjlim`, the same bias points and tolerances.
**Where**: `crates/piperine-transpile/tests/analog/limit_site.rs`
**Depends on**: T5
**Reuses**: `limit.rs`, `Written::eval`
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] `a_limit_writes_proposed_and_limited`, `old_is_seed_or_last_by_age_and_static`, `the_seed_is_kept_when_the_limited_value_falls_below` pass on the compiled module with unchanged expectations
- [x] A value that differs from the hand-written one stops the task and is reported
- [x] `coverage.tsv` rows `moved`; repoint map applied
- [x] Gate passes: `cargo test -p piperine-transpile --test analog`, `cargo test -p piperine-interpreter`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(transpile): the limit site is asserted on the compiled diode`

---

### T7: Move the stimulus test onto the compiled source

**What**: Move `a_stimulus_writes_its_phasor` from `stimulus.rs` to `crates/piperine-transpile/tests/analog/stimulus_site.rs` over a compiled body.
**Where**: `crates/piperine-transpile/tests/analog/stimulus_site.rs`
**Depends on**: T6
**Reuses**: `stimulus.rs`
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] `RE = mag·cos(phase)`, `IM = mag·sin(phase)` and the exact case with no phase are asserted as before
- [x] `coverage.tsv` row `moved`; repoint map applied
- [x] Gate passes: `cargo test -p piperine-transpile --test analog`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(transpile): the stimulus site is asserted on the compiled source`

---

### T8: Move the terms tests and the two evaluating shape tests

**What**: Move the tests of `terms.rs` and the two evaluating tests of `shape.rs` (`a_value_of_the_wrong_layout_faults_naming_the_param`, `a_where_declares_a_check_pin_and_function`) and the binding half `a_block_without_contributions_binds` that T3 split out of `a_block_without_contributions_gives_no_term` (`DeviceHandle::create` of the `Quiet` body from `HandCircuits::quiet()` succeeds) to `crates/piperine-transpile/tests/analog/terms_function.rs` over compiled bodies. Decide `an_undeclared_read_never_steers_the_walk`: moved if the compiled function holds the same rule for a read it does not declare, else `removed: only subject` with the reason in the ledger.
**Where**: `crates/piperine-transpile/tests/analog/terms_function.rs`
**Depends on**: T7
**Reuses**: `terms.rs`, `residue.rs` (the affine fold already asserted bit for bit)
**Requirement**: IR-08
**Executor**: Opus

**Done when**:

- [x] Every moved test asserts the bits, ulps and partials it asserted; a duplicate of a `residue.rs` test is not written twice: the ledger row names the `residue.rs` test as `kept-compiled`
- [x] A bit that differs on the compiled module stops the task and is reported
- [x] `coverage.tsv` holds a row for each of the 13 tests
- [x] Gate passes: `cargo test -p piperine-transpile --test analog`, `cargo test -p piperine-interpreter`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(transpile): the terms function is asserted on the compiled bodies`

---

### T9: Move the dual rules onto the runtime's dual

**What**: Move the rule tests of `crates/piperine-interpreter/src/dual.rs` onto `RealDual` in the tests of `crates/piperine-transpile/src/runtime/real.rs`; remove `dual_gives_the_interpreters_values_and_tangents` and the `Reference` import; for each of the five unit tests of `walk.rs`, move it to `tests/print/` when it asserts a rule of the language no compiled test holds, else record `removed: only subject`.
**Where**: `crates/piperine-transpile/src/runtime/real.rs`
**Depends on**: T8
**Reuses**: `the_differentiable_rows_agree_with_finite_differences`
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] Sum, product, quotient, negation, `exp`/`ln`/`sqrt`, chain and `abs` rules are asserted on `RealDual` with the closed forms of `dual.rs`; `abs_has_the_derivative_of_sign` exists once
- [x] `coverage.tsv` holds the 14 unit tests and the removed reference test
- [x] Gate passes: `cargo test -p piperine-transpile --lib`

**Tests**: unit
**Gate**: Quick

**Commit**: `test(transpile): the dual rules are asserted on the runtime's dual`

---

### T10: Move the circuit tests; the last interpreter legs of transpile

**What**: Move from `circuit.rs` to `crates/piperine-transpile/tests/compile/circuits.rs`, over `Compiled`: the divider at 7.5 V, the diode at the Shockley point, the RC at -3 dB, the held node that starts the transient, the binding of instances, nodes and params, the default of an unset param, the `where` that refuses a set. In `compiled.rs` keep `modules_come_through_the_symbol` against the plan and `the_compiled_divider_solves` against 7.5 V at 1e-12; remove `the_interpreter_has_no_unit` from `fused_library.rs`; delete the `piperine-interpreter` dev-dependency of `piperine-transpile`.
**Where**: `crates/piperine-transpile/tests/compile/circuits.rs`
**Depends on**: T9
**Reuses**: `circuit.rs` helpers, `tests/compile/session.rs`
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] Each moved test asserts its closed form with its tolerance unchanged
- [x] `git grep piperine_interpreter -- crates/piperine-transpile` is empty; the transpile row of `dependency_graph.rs` does not name it
- [x] `coverage.tsv` holds the 12 tests of `circuit.rs` and the three of `compiled.rs`/`fused_library.rs`
- [x] Gate passes: `cargo test -p piperine-transpile`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(transpile): the hand-built circuits run compiled; transpile drops the interpreter`

---

### T11: Re-pin the guards after phase 2

**What**: Re-pin the census, the verdict rows, the worklists and `data/target_plan.tsv` for the tests phase 2 moved and removed.
**Where**: `.specs/features/code-clarity/suite-report.md`
**Depends on**: T10
**Reuses**: commit `f7aed7c08` as the form of a re-pin
**Requirement**: IR-02
**Executor**: Sonnet

**Done when**:

- [x] `cargo test -p piperine-repository-guards` passes
- [x] The after rows of `piperine-interpreter`, `piperine-plan`, `piperine-transpile` are the census; no row is edited by estimate

**Tests**: none
**Gate**: Guards

**Commit**: `test(guards): the census and the verdict rows of the moved interpreter tests`

---

### T12: The parity bench compiles by default

**What**: `Bench::load`, `Bench::load_file` and `OperatingPoint::compare` build the compiled design; the four tests of `tests/harness/bench.rs` run on it.
**Where**: `crates/piperine-parity/src/bench.rs`
**Depends on**: None (the phase before it is complete)
**Reuses**: `Bench::load_on(.., Backend::Rust)`, `compile_cache.rs`
**Requirement**: IR-09
**Executor**: Opus

**Done when**:

- [x] `a_twin_loads_into_a_bound_circuit`, `nodes_and_sources_are_reached_by_circuit_names`, `a_skipped_reference_still_solves_the_msl_side`, `a_failing_stage_is_named_with_its_diagnostics` pass with ngspice present and every expected value unchanged
- [x] A value outside its contract stops the task and is reported; `contract.rs` is not edited
- [x] `coverage.tsv` rows `kept-compiled`
- [x] Gate passes: `cargo test -p piperine-parity --test harness -- --nocapture`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(parity): the bench of a twin compiles by default`

---

### T13: The parity harness has no backend

**What**: Delete `src/backend.rs` (`BackendSelection`), the interpreter arm and `backend` field of `Bench`, `load_on`/`load_file_on`/`compare_on` (their bodies become `load`/`load_file`/`compare`), the `backend` argument of `HostRun::new`, `Point.backend` with `with_backend` and the `backend:` line of the panic; every test of `crates/piperine-parity/tests/` and root `tests/scenarios.rs` runs once, compiled; `tests/parity/backends.rs` is deleted (differential), `tests/parity/backend.rs` keeps `the_rust_bench_runs_loaded_modules` (its compiled half) in `bench_library.rs`; `deviation.rs` loses `COMPILED_ONLY`; `corpus.rs` `NOT_COMPARING` follows; the `piperine-interpreter` dependency of `piperine-parity` is deleted.
**Where**: `crates/piperine-parity/src/bench.rs`
**Depends on**: T12
**Reuses**: agent inventory in design.md "Parity with ngspice"
**Requirement**: IR-09
**Executor**: Sonnet

**Done when**:

- [x] The 22 tests that looped keep every assertion; the 23 scenarios of `tests/scenarios.rs` run once each
- [x] `contract.rs` diff: the `backend` field, `with_backend`, the panic line; no number
- [x] `coverage.tsv`: `backends.rs` `removed: differential`; three tests of `backend.rs` and `a_rejection_names_the_backend` `removed: only subject`; the rest `kept-compiled`; repoint map applied
- [x] Gate passes with ngspice: `cargo test -p piperine-parity -- --nocapture`, `cargo test -p piperine --test scenarios -- --nocapture`

**Tests**: integration
**Gate**: Full

**Commit**: `refactor(parity): the harness runs the compiled design, with no backend`

---

### T14: Re-pin the guards after phase 3

**What**: Re-pin the census and verdict rows; delete from `data/parity_oracles.tsv` the four `piperine-parity` rows of removed tests (`a_rejection_names_the_backend`, `an_unknown_backend_is_refused_naming_both`, `both_backends_agree_on_the_core_circuits`, `the_variable_selects_one_backend`) and none other and fix the parity row of `dependency_graph.rs`.
**Where**: `crates/piperine-repository-guards/data/parity_oracles.tsv`
**Depends on**: T13
**Reuses**: spec.md A8
**Requirement**: IR-02
**Executor**: Sonnet

**Done when**:

- [x] Only rows whose test `coverage.tsv` marks `removed` leave; the commit message lists them
- [x] `cargo test -p piperine-repository-guards` passes

**Tests**: none
**Gate**: Guards

**Commit**: `test(guards): the parity oracles and the census without the backend tests`

---

### T15: The analyses and grid tests of the host run compiled

**What**: In `crates/piperine-api/tests/analyses/analyses.rs` and `tests/records/grid.rs`, the tests that loop over `["interp", "rust"]` run the compiled design once and the tests that used the interpreter as a cheap session open a compiled one over the target's shared cache.
**Where**: `crates/piperine-api/tests/analyses/analyses.rs`
**Depends on**: None (the phase before it is complete)
**Reuses**: the `rust` helpers of the same files
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] Every assertion is unchanged; test names lose `_on_both_backends`
- [x] The run time of the two targets before and after is in the commit message
- [x] `coverage.tsv` rows `kept-compiled`; repoint map for the renamed tests applied
- [x] Gate passes: `cargo test -p piperine-api --test analyses --test records`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(api): the analyses and grid tests run the compiled design`

---

### T16: The session tests of the host run compiled

**What**: In `crates/piperine-api/tests/session/` (`session.rs`, `natures.rs`, `probes.rs`, `fusion.rs`) and the unit test helper `StructuralSession` of `src/session.rs`, every session opens compiled; the three interpreter refusals of `session.rs` are removed (only subject); the interpreter case of `each_reason_a_run_is_not_fused_is_named` and `divider()` stay until T28.
**Where**: `crates/piperine-api/tests/session/session.rs`
**Depends on**: T15
**Reuses**: `SessionOpening::flags(.., "rust", ..)`
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] Every kept test has its assertions unchanged; `SessionOpening::unused()` is gone
- [x] Removed: `the_interpreter_refusal_names_the_body_and_the_rust_backend`, `a_top_with_a_node_port_is_refused_by_the_interpreter_naming_the_host_source`, `describing_a_set_the_interpreter_cannot_derive_names_the_interpreter_not_the_plan`; the commit message names them
- [x] `coverage.tsv` and repoint map updated; run time before and after in the commit message
- [x] Gate passes: `cargo test -p piperine-api --test session --lib`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(api): the session tests run the compiled design`

---

### T17: The params tests of the host run compiled

**What**: In `crates/piperine-api/tests/params/` (`options.rs`, `option_reach.rs`, `noise.rs`) and `tests/host/derived.rs`, every session opens compiled; `the_interpreter_refuses_a_set_a_method_call_placement_derives_from` is removed (only subject).
**Where**: `crates/piperine-api/tests/params/options.rs`
**Depends on**: T16
**Reuses**: `OptionsSession::rust()`
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] Every kept assertion is unchanged, the step counts of `a_smaller_trtol_takes_more_steps` and `a_run_past_max_steps_fails_and_succeeds_when_raised` included; a count that differs stops the task
- [x] `coverage.tsv` and repoint map updated; run time before and after in the commit message
- [x] Gate passes: `cargo test -p piperine-api --test params --test host`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(api): the params tests run the compiled design`

---

### T18: The command line's twins and commands tests run compiled

**What**: `crates/piperine-cli/tests/twins.rs` runs each twin once (`BOTH`, `COMPILED_ONLY` gone; `the_two_backends_print_the_same_bytes` removed, differential; the two `_run_on_both_backends` tests renamed `the_three_op_twins_run` and `the_sweep_and_transient_twins_run`); `commands/commands.rs` stops setting `PIPERINE_BACKEND=interp` (`piperine_on` deleted) and asserts the `compiled`/`cached` lines of `build`.
**Where**: `crates/piperine-cli/tests/twins.rs`
**Depends on**: T17
**Reuses**: the goldens of `twins.rs`
**Requirement**: IR-08
**Executor**: Sonnet

**Done when**:

- [x] Every golden comparison passes byte for byte on the compiled design
- [x] `build_prints_one_line_per_run`, `verbose_prints_a_source_path_that_exists`, `build_goes_on_after_a_failing_run_and_exits_1`, `build_and_run_fail_with_the_check_diagnostic` keep their assertions with the compiled lines
- [x] `coverage.tsv` and repoint map updated
- [x] Gate passes: `cargo test -p piperine-cli --test twins --test commands`

**Tests**: integration
**Gate**: Quick

**Commit**: `test(cli): the twins and the commands run the compiled design`

---

### T19: Re-pin the guards after phase 4

**What**: Re-pin the census, the verdict rows and the three `piperine-cli` rows of `data/parity_oracles.tsv` (one removed, two renamed).
**Where**: `.specs/features/code-clarity/suite-report.md`
**Depends on**: T18
**Reuses**: T14
**Requirement**: IR-02
**Executor**: Sonnet

**Done when**:

- [x] `cargo test -p piperine-repository-guards` passes; the commit message lists the oracle rows that changed

**Tests**: none
**Gate**: Guards

**Commit**: `test(guards): the census after the host tests left the interpreter`

---

### T20: The command line offers no backend

**What**: Remove the `--backend` row and its override from `cli.rs`; `RunCommand::selected` and `RunCommand::backend` stop reading a flag and the variable (they pass `None` and keep compiling against the api as it is until T30); `tests/commands/run.rs` replaces `a_bad_backend_exits_2_for_the_flag_and_1_otherwise` with `the_backend_flag_is_an_unknown_argument` (exit 2, for `run`, `build`, `test`, `info`) and `the_backend_variable_changes_nothing` (equal stdout with `PIPERINE_BACKEND=interp`, `=spice` and unset); `tests/book.rs` drops `("backend", "--backend")` and the `PIPERINE_BACKEND` span assertion; every `env_remove("PIPERINE_BACKEND")` goes.
**Where**: `crates/piperine-cli/src/cli.rs`
**Depends on**: None (the phase before it is complete)
**Reuses**: `usage::an_unknown_command_or_flag_exits_2`
**Requirement**: IR-04
**Executor**: Sonnet

**Done when**:

- [x] `piperine run --help` lists no `--backend`; `every_run_key_has_its_flag` passes without it
- [x] The two new tests pass and their rows leave `allowances/proof_ledger.tsv`
- [x] `coverage.tsv` holds the removed test (`removed: only subject`)
- [x] Gate passes: `cargo test -p piperine-cli`

**Tests**: integration
**Gate**: Quick

**Commit**: `feat(cli)!: the command line has no --backend and reads no PIPERINE_BACKEND`

---

### T21: The first line of run and info names no backend

**What**: `run <name>: <analysis>, top <Top>` and `info <name>: top <Top>` in `commands/run.rs` and `info.rs`; the 51 Book listings that open with the header, their 51 block fingerprints in `tests/book/inventory.tsv`, the claim `cli~e7ed5598` (sentence, row, citing test), the 16 header literals of the cli tests, `README.md:75` and `.github/workflows/release.yml:113` (`grep -q "run step: transient, top Step"`).
**Where**: `docs/book/content.html`
**Depends on**: T20
**Reuses**: design.md "Documents"; the paste-ready rows the inventory guard prints
**Requirement**: IR-04, IR-12
**Executor**: Sonnet

**Done when**:

- [x] `run_prints_header_records_blank_line_and_table` and `info_prints_params_ports_and_streams` assert the new lines
- [x] `grep -c ', backend ' docs/book/content.html` is 0; only the first line of each of the 51 listings changed
- [x] Gate passes: `cargo test -p piperine-cli`, `cargo test -p piperine --test book`

**Tests**: integration
**Gate**: Full

**Commit**: `feat(cli)!: the first line of run and info names no backend`

---

### T22: The Book's cli chapter describes one path

**What**: In the `cli` chapter: the run-table listing loses `backend = "rust"` (cli#7), the key/flag table loses its `backend` row, the section "Two backends" becomes "Always compiled" (a Rust compiler is needed; the first run of a design compiles it and says so; the result is cached; a run never compiles during an analysis), `check` "without building the design", `build` "compiles the top of every run", the `build` output loses the `interp` line (cli#48); `solver` line 11939 loses `backend` from the key list.
**Where**: `docs/book/content.html`
**Depends on**: T21
**Reuses**: the sentences that stay (line 7976)
**Requirement**: IR-12
**Executor**: Sonnet

**Done when**:

- [x] Rows cli#7 and cli#48 re-pinned exactly; every new sentence the claim detector flags has a row and a test that cites it, or is worded as prose it does not flag
- [x] Gate passes: `cargo test -p piperine --test book`, `cargo test -p piperine-cli --test book`, `cargo test -p piperine-language --test spec_structure`

**Tests**: listing and claim tests
**Gate**: Full

**Commit**: `docs(book): the command line chapter has one way to run`

---

### T23: Re-pin the guards after phase 5

**What**: Re-pin the census and verdict rows for the cli tests added and removed.
**Where**: `.specs/features/code-clarity/suite-report.md`
**Depends on**: T22
**Reuses**: T14
**Requirement**: IR-02
**Executor**: Sonnet

**Done when**:

- [x] `cargo test -p piperine-repository-guards` passes

**Tests**: none
**Gate**: Guards

**Commit**: `test(guards): the census after the command line lost its backend`

---

### T24: The Book's host chapter loses the interp scenario

**What**: Remove host#4 to host#7 (the `sh`, Python, Rust and output blocks of the scenario `interp`) and the sentences about `session.backend` and `interpreted` from "Backends, the compiler and threads", renamed "The compiler and threads"; `built` is `compiled` or `cached`; remove rows 1012 to 1015 of the inventory, `"interp"` from `SCENARIOS` (`tests/book/host.rs`, 12 to 11), `env_remove("PIPERINE_BACKEND")`, and the `backend="interp"` lines of `test_book.py:170-174` with the claim `host~fde46ee9` reworded to "The design cannot be built or run: a Rust compiler that is missing or fails." (row, `host.rs:264-268`, `test_book.py`).
**Where**: `docs/book/content.html`
**Depends on**: None (the phase before it is complete)
**Reuses**: design.md "Documents"
**Requirement**: IR-12
**Executor**: Sonnet

**Done when**:

- [x] The eleven scenarios left build and print what the Book shows, in Rust and in Python
- [x] Gate passes: `cargo test -p piperine --test book`, `Run py`

**Tests**: listing and claim tests
**Gate**: Full

**Commit**: `docs(book): the host chapter has no interp scenario`

---

### T25: The Python host offers no backend

**What**: Remove `_Backend` (`src/backend.rs`), the keyword `backend` (`src/request.rs`: `KEYS` 36 to 35), `OpenedSession.backend`, the `backend` getter and its use in `__repr__`, the `"interpreted"` arm (`src/session.rs` matches `SessionBuilt` with the variant still present until T29: the arm becomes unreachable code removed in T29, so here it maps to `Failure::Backend`); in the facade remove `Backend`, `Session.backend`, rename `backend.py` to `built.py`; fix `_piperine.pyi`, `__init__.py`; tests: remove the four tests of the choice, the `interp` halves of two, `Reading.bistable` opens compiled; `host_surface.tsv`: the rows of `Backend*` (34 to 40), `RuntimeSelection*`, `SelectionError` (199 to 204) and `Session::backend` (210) become `exception` rows with the reason "the host has one way to run; the Rust item leaves in interpreter-removal T29/T30"; row 239 says `compiled` or `cached`; `api_cases.tsv` rows 23 to 28 and 82 leave; `test_host_surface.py` lists follow and `test_a_changed_default_or_shape_fails_the_gate` injects a variant of another bound enum.
**Where**: `crates/piperine-python/src/session.rs`
**Depends on**: T24
**Reuses**: `test_an_unknown_keyword_is_request_error_p0010`
**Requirement**: IR-05
**Executor**: Sonnet

**Done when**:

- [x] New test `test_the_backend_keyword_is_an_unknown_keyword` (`Session(..., backend="rust")` and `Project.session(..., backend="rust")` raise `RequestError` `P0010` before anything is read) passes
- [x] `Run pysurface` prints `NO PYTHON BACKEND` once the exception rows leave in T30; here the grep hits are those rows only
- [x] `coverage.tsv` holds the removed Python tests
- [x] Gate passes: the `**Build**` line, `Run py`

**Tests**: integration (installed package)
**Gate**: Full

**Commit**: `feat(python)!: the Python host has no backend`

---

### T26: No test names the default backend

**What**: Remove `backend: Some("rust".into())` (and `flags(.., "rust", ..)` arguments, `with_backend("rust")` leftovers) from every test and helper: `crates/piperine-api/tests/`, `crates/piperine-parity/tests/` and `src/digital_session.rs`, `tests/book/compiler.rs`, `tests/book/structure.rs`, `crates/piperine-api/src/request.rs` test manifest (`backend = "rust"` line and its assertion; `RUN_KEYS.len()` stays 36 until T30).
**Where**: `crates/piperine-api/tests/session/session.rs`
**Depends on**: None (the phase before it is complete)
**Reuses**: the default of `Backend::choose` is `rust`
**Requirement**: IR-03
**Executor**: Sonnet

**Done when**:

- [x] `git grep -n 'backend: Some' -- crates tests` is empty outside `crates/piperine-api/src` and `crates/piperine-cli/src`
- [x] No assertion changes besides the removed `step.backend` one
- [x] Gate passes: `cargo test -p piperine-api`, `cargo test -p piperine --test book`, `cargo test -p piperine-parity --no-run`

**Tests**: integration
**Gate**: Full

**Commit**: `test: no test names the default backend`

---

### T27: Derived params come from the compiled design alone

**What**: Delete `Evaluated` and the `piperine_interpreter` import of `params.rs`; add `Underived`; `Params::set`, `changes`, `changes_integer`, `changes_composite`, `changes_exact`, `changes_from` and the eight `Session` methods, `session/host.rs` and `session/sweep.rs` take `&dyn Derive`; the `None` arm and its text are deleted; `Session::describe` passes the compiled design when the request sets a param and the plan has a binding, else `&Underived`, and builds nothing then; the doc comments of `params.rs` and `describe` say so.
**Where**: `crates/piperine-api/src/params.rs`
**Depends on**: T26
**Reuses**: `impl Derive for Compiled`, `session.rs:922-928`; design.md "Underived"
**Requirement**: IR-07
**Executor**: Opus

**Done when**:

- [x] Unit test `a_derive_of_a_design_that_was_not_compiled_is_e0802` (a set of `Top.t` with `&Underived`: `E0802`, the message names `Top.m.rr` and "was not compiled", names no backend, nothing written) replaces `the_interpreter_refuses_a_set_others_derive_from`
- [x] Integration tests in `tests/session/session.rs`: `describing_a_request_shows_the_values_a_run_derives_of_every_param_type` (the renamed existing test, assertions unchanged) and `describing_a_request_that_sets_no_param_builds_nothing` (the settings closure is never called; also for a set on a design with no binding)
- [x] `a_set_derives_its_children`, `a_refused_child_restores_every_param`, `a_derived_param_cannot_be_set_directly` and every test of `tests/host/derived.rs` pass unedited apart from `Some(&Scales)` becoming `&Scales`
- [x] `git grep -nE 'Evaluated|InterpreterWalk|Option<&dyn Derive>' -- crates/piperine-api` is empty
- [x] Gate passes: `cargo test -p piperine-api`, `cargo test -p piperine-cli --test commands info`

**Tests**: unit + integration
**Gate**: Quick

**Commit**: `refactor(api): derived params come from the compiled design alone`

---

### T28: The fusion report has no interpreter reason

**What**: Delete `FusionOff::Interpreter` and its text; `FusionDecision::of(options, ir)`; the docs of `FusionRunReport` lose the interpreter; read `tests/digital_bench/report.rs`: if no caller passes `None`, `FusionRunReport::of` takes the plan and the report by value; `tests/session/fusion.rs` loses the interpreter case and `divider()`.
**Where**: `crates/piperine-api/src/fusion.rs`
**Depends on**: T27
**Reuses**: `each_reason_a_run_is_not_fused_is_named`
**Requirement**: IR-03
**Executor**: Sonnet

**Done when**:

- [x] `each_reason_a_run_is_not_fused_is_named` asserts the three reasons `Asked`, `DeclaredTimePoints`, `SettleEvent` with their texts unchanged, and that `FusionOff` has no fourth (an exhaustive `match` in the test)
- [x] Gate passes: `cargo test -p piperine-api --test session --test digital_bench`

**Tests**: integration
**Gate**: Quick

**Commit**: `refactor(api): a run that is not fused names three reasons`

---

### T29: A session always holds a compiled design

**What**: `Session::bind` compiles and returns `(CircuitInstance, Compiled)`; `Session.compiled` is a `Compiled`; the interpreter arm, its two texts and the `piperine-interpreter` dependency of `piperine-api` are deleted; `SessionBuilt::Interpreted` is deleted with its arms in `piperine-cli/src/commands/build.rs` and `piperine-python/src/session.rs`; `Session::backend()` and the field are deleted; `host_surface.tsv` loses the row of `Session::backend` and the `Interpreted` shape adaptation.
**Where**: `crates/piperine-api/src/session.rs`
**Depends on**: T28
**Reuses**: the `Backend::Rust` arm of `bind`
**Requirement**: IR-03, IR-04
**Executor**: Opus

**Done when**:

- [x] `built()` has two arms; `initial_params` takes `&Compiled`; no `Option<Compiled>` is left in `session.rs`, `session/host.rs`, `session/sweep.rs`
- [x] `build_prints_one_line_per_run` asserts `built <name>: compiled` then `cached` on a second build and that no line holds `interp`
- [x] `git grep piperine_interpreter -- crates/piperine-api` is empty; the api row of `dependency_graph.rs` does not name it
- [x] Gate passes: `cargo test -p piperine-api`, `cargo test -p piperine-cli`, `Run py`

**Tests**: unit + integration
**Gate**: Full

**Commit**: `refactor(api)!: a session always holds a compiled design`

---

### T30: The host library has no backend

**What**: Delete `src/backend.rs`, its exports (`lib.rs`, `prelude.rs`), `RuntimeSelection`, `SelectionError`, `BACKEND_VARIABLE` (the two settings tests stay on `Settings`), `RunSpec.backend`, `Keys.backend`, `RequestOverrides.backend`, the `backend` arm of `run_table.rs` and `"backend"` of `RUN_KEYS` (35; the slice of `option_keys_are_read_for_every_analysis` re-taken by key name); the command line (`run.rs`, `build.rs`, `test.rs`, `info.rs`) and the Python layer (`src/session.rs`) call `Settings::from_environment()` and map its failure to `Failure::Backend`; `host_surface.tsv` loses the exception rows of T25; the doc of `Failure::Backend` reads "the design could not be built, bound or run".
**Where**: `crates/piperine-api/src/request.rs`
**Depends on**: T29
**Reuses**: `run_table.rs:111` (the unknown key), `build.rs:42-47` (the settings mapping)
**Requirement**: IR-03, IR-04, IR-05
**Executor**: Opus

**Done when**:

- [x] Unit test `a_run_key_named_backend_is_an_unknown_key` (`[run.x] backend = "rust"`: `P0010` at the key's span, the message lists the 35 keys) passes in `request.rs`
- [x] `Run surface` prints `NO BACKEND SURFACE`; `Run pysurface` prints `NO PYTHON BACKEND` (`Run surface` but one line: the inventory row of the Book's claim `host~4e546992`, which changes with the Book in T38; see Handoff)
- [x] A missing `rustc` through `run`, `build`, `test`, `info` and the Python `Session` is the same `Failure::Backend` text as before this task
- [x] `coverage.tsv` holds the four removed unit tests of `backend.rs` and `settings.rs` (only subject)
- [x] Gate passes: `cargo test -p piperine-api`, `cargo test -p piperine-cli`, `cargo test -p piperine --test book`, `Run py`

**Tests**: unit + integration
**Gate**: Full

**Commit**: `refactor(api)!: the host library has no backend`

---

### T31: The compiler's failures name no interpreter

**What**: Delete the clauses "the interpreter backend needs no compiler" and "…needs no linker" from `crates/piperine-transpile/src/error.rs` and reword "the compiled backend needs" to "Piperine needs"; `tests/compile/rustc.rs::a_missing_compiler_is_named_and_the_interpreter_is_offered` becomes `a_missing_compiler_is_named_with_how_to_provide_one`, `piperine-api` `a_missing_rustc_names_rustc_and_the_interpreter` becomes `a_missing_rustc_names_rustc`; each keeps its assertions on `rustc`, the names looked for and `PIPERINE_RUSTC`, adds one that the text holds no `interp`, and loses only the assertion of the removed clause; `toolchain.rs:162` follows.
**Where**: `crates/piperine-transpile/src/error.rs`
**Depends on**: T30
**Reuses**: the two texts as they are
**Requirement**: IR-06
**Executor**: Sonnet

**Done when**:

- [x] A test of the linker text asserts the install hint and no `interp` (`a_missing_linker_is_named_with_its_install_hint`, new if none exists)
- [x] `coverage.tsv` rows `kept-compiled` with the note "interpreter clause removed with its subject"; repoint map for the two renames applied
- [x] Gate passes: `cargo test -p piperine-transpile --test compile`, `cargo test -p piperine-api --test session`

**Tests**: integration
**Gate**: Quick

**Commit**: `fix(transpile): the compiler's failures name no interpreter`

---

### T32: Re-pin the guards after phase 7

**What**: Re-pin the census, the verdict rows, `worklists/test_only_items.tsv` and `single_implementor_traits.tsv` (a `kept:` row for `Derive` or `Modules` only if the guard lists it, with the reason of spec.md A13).
**Where**: `.specs/features/code-clarity/suite-report.md`
**Depends on**: T31
**Reuses**: T14
**Requirement**: IR-02
**Executor**: Sonnet

**Done when**:

- [x] `cargo test -p piperine-repository-guards` passes

**Tests**: none
**Gate**: Guards

**Commit**: `test(guards): the census after the host library lost its backend`

---

### T33: Delete the crate

**What**: Delete `crates/piperine-interpreter` (source, `frozen.rs`, `partials.rs` and what is left of its target), its entries in `members` and `default-members` of the root `Cargo.toml`, and regenerate `Cargo.lock`.
**Where**: `Cargo.toml`
**Depends on**: None (the phase before it is complete)
**Reuses**: -
**Requirement**: IR-01
**Executor**: Sonnet

**Done when**:

- [x] `coverage.tsv` holds every remaining test of the crate: `frozen.rs` (15) `removed: only subject`, `partials.rs` `removed: differential` naming `every_compiled_function_passes_verify_partials`, the rest as decided by T3 to T10; `Run coverage` prints `COVERAGE LEDGER COMPLETE`
- [x] The repoint map retires or replaces every proof that names the crate's target (about 62 in 17 files); `retired.tsv` is written by the tool
- [x] `cargo build --workspace --all-targets` passes with zero warnings; no other crate changed
- [x] The commit message says the tests of `frozen.rs` are removed because their only subject is the interpreter

**Tests**: none
**Gate**: Quick

**Commit**: `chore!: remove the crate piperine-interpreter`

---

### T34: The guards and the architecture have no interpreter

**What**: `workspace_shape.rs` (`DEFAULT_MEMBERS`, `KEPT_CRATES`), `dependency_graph.rs` (the crate's row), `structure.rs` (`ARCHITECTURE_STEPS`, 11) with the path line, the step row, the crate row and the paragraph of `ARCHITECTURE.md` ("`plan` reads the `Ir` once per body, and the transpiler prints what the plan holds"), `unnamed_tests.rs` (`JUDGED_CRATES`, 14), `data/target_plan.tsv`, `worklists/long_functions.tsv` (3 rows), `worklists/duplicate_tests.tsv` (2 rows), `uncited_tests.tsv` (the crate's rows), the after and difference tables of `suite-report.md` (the row `piperine-interpreter` at zeros, the total, and one sentence saying the crate was removed by this feature).
**Where**: `crates/piperine-repository-guards/tests/boundaries/workspace_shape.rs`
**Depends on**: T33
**Reuses**: design.md "Guards"
**Requirement**: IR-02, IR-13
**Executor**: Sonnet

**Done when**:

- [x] `cargo test -p piperine-repository-guards` passes, all nine targets
- [x] `Run gone` prints `INTERPRETER CRATE GONE` apart from the documents T37 to T40 still hold; this task leaves none in `crates/` and `ARCHITECTURE.md`

**Tests**: none
**Gate**: Guards

**Commit**: `test(guards): the workspace, the architecture and the census without the interpreter`

---

### T35: The sources' comments name one path

**What**: Reword every comment and doc comment under `crates/*/src` that names the interpreter, "both backends", "the two backends" or "the compiled backend" as a contrast (inventory: `piperine-plan/src/{lib,netlist,plan/authored}.rs`, `piperine-transpile/src/{lib,compiled,transpiler,runtime/real,print/expression,print/analog,print/analog/limit,print/analog/site,settings}.rs` and its `Cargo.toml` description, `piperine-ir/src/{reserved,contributions,differentiate,model/body,model/reading/dependencies}.rs`, `piperine-language/src/elaboration/{elaborator,constants,structure/hoist,analog/partial,analog/blocks,value/expressions}.rs`, `piperine-abi/src/device.rs`, `piperine-analog-solver/src/device/flow.rs`, `piperine-api/src/{lib,session,project,failure,failure/report}.rs`, `piperine-cli/src/{cli,commands/*}.rs`, `piperine-parity/src/{lib,source,source/run,buck_fixture,digital_session}.rs`, the two fixture crates). A comment that cites an interpreter test cites the test that replaced it (`coverage.tsv`).
**Where**: `crates/piperine-transpile/src/lib.rs`
**Depends on**: None (the phase before it is complete)
**Reuses**: spec.md A9
**Requirement**: IR-01
**Executor**: Sonnet

**Done when**:

- [x] `git grep -nIiwE 'interp|interpreter|interpreters|backends?' -- 'crates/*/src' 'crates/*/Cargo.toml'` prints only: `Failure::Backend` and its docs, the linear solver's `*_with_backend`, the log filter comment of `piperine-solver/src/analyses/context.rs`, the Python interpreter of `piperine-cli/src/commands/py.rs`
- [x] No code line changes: `git diff --stat` shows comment and description lines only; the `**Build**` line and `cargo test -p piperine-repository-guards --test documentation --test naming` pass

**Tests**: none
**Gate**: Quick

**Commit**: `docs: the sources' comments describe one path`

---

### T36: The tests' comments and the twin headers name one path

**What**: The same rewording for `crates/*/tests`, root `tests/` and `crates/piperine-python` (docstrings, `conftest.py`), test names that say `backend` where the test is not about `Failure::Backend` (for instance `check_runs_every_stage_and_no_backend`, `the_rust_backend_prints_one_source_file…`, `the_compiled_backend_compiles_once…`: renamed with a repoint map and their inventory rows), and the `//!` headers of `tests/e2e/twins/{delay_tline,noise_rc,noise_diode,noise_switch}.msl`.
**Where**: `tests/e2e/twins/noise_rc.msl`
**Depends on**: T35
**Reuses**: spec.md A9
**Requirement**: IR-01
**Executor**: Sonnet

**Done when**:

- [x] The same grep over `crates/*/tests`, `tests`, `crates/piperine-python` prints only `Failure::Backend`/`BackendError`/stage `backend` lines, Python-interpreter lines and ngspice's `.options interp` in `.cir` files
- [x] The four twins print their goldens and agree with ngspice; no golden file changes
- [x] Gate passes: `cargo test -p piperine-language --test msl_corpus --test msl_format` (or the targets that hold them after T1), `cargo test -p piperine-cli --test twins`, `cargo test -p piperine-parity --test parity -- --nocapture`, `cargo test -p piperine --test book`, `cargo test -p piperine-repository-guards`

**Tests**: none
**Gate**: Full

**Commit**: `docs(test): the tests' comments and the twin headers describe one path`

---

### T37: The Book's compiler and structure chapters describe one path

**What**: `compiler`: the status callout, the stages diagram (no `Interpreter` node), stage 5, the section "Two backends" becomes "One path: compiled Rust" keeping the sentence of `compiler~931761f9` word for word; `structure`: the diagram and the table lose the interpreter, `piperine-plan` "Turns each body into the shape the solver expects… The transpiler prints what the plan holds.", `piperine-transpile` keeps the sentence of `structure~f9cbf76a`, "Three rules" line 12145; `welcome` lines 147 and 434; `cheatsheet#12` (`--backend interp` leaves, row re-pinned); `abi` line 9633; `device-authoring` line 11530 ("such as a compiled model and a hand-written device"); `spec_structure/book.rs:442` drops the `--backend` span assertion.
**Where**: `docs/book/content.html`
**Depends on**: None (the phase before it is complete)
**Reuses**: design.md "Documents"
**Requirement**: IR-12
**Executor**: Sonnet

**Done when**:

- [x] Claims 749 and 813 keep their ids; every new flagged sentence has a row and a citing test or is prose the detector does not flag
- [x] Gate passes: `cargo test -p piperine --test book`, `cargo test -p piperine-cli --test book`, `cargo test -p piperine-language --test spec_structure`

**Tests**: listing and claim tests
**Gate**: Full

**Commit**: `docs(book): the compiler and structure chapters describe one path`

---

### T38: The Book's host chapter describes one path

**What**: `host`: "Setting up" (a Rust compiler and a place for the cache; `Settings::from_environment()` reads both the way the command does; the claim `host~4e546992` rewritten without `RuntimeSelection`, its row re-pinned), the project table ("Every stage before the design is built"), the key table loses `backend`, the paragraph of the selection is deleted, "the design is built" in the life of a session, "The library never falls back: if the compiler cannot be found or run, the failure is a `BackendError` with the compiler's own cause."
**Where**: `docs/book/content.html`
**Depends on**: T37
**Reuses**: the text T24 left
**Requirement**: IR-12
**Executor**: Sonnet

**Done when**:

- [x] `Run booktext` prints `BOOK HAS ONE PATH`; `grep -ci backend docs/book/content.html` counts only lines of `BackendError`, `Failure::Backend` and the stage `backend`
- [x] `python3 docs/book/build.py` builds the Book with no error
- [x] Gate passes: `cargo test -p piperine --test book`, `cargo test -p piperine-cli --test book`, `Run py`

**Tests**: listing and claim tests
**Gate**: Full

**Commit**: `docs(book): the host chapter describes one path`

---

### T39: CLAUDE.md and README.md describe one path

**What**: `CLAUDE.md`: the pipeline diagram (one line between `piperine-plan` and `piperine-abi`), the owner list (`Transpiler`), the crate table (no interpreter row; `piperine-plan` "What the transpiler reads: a body's ABI shape and function table; the design's circuit"; `piperine-transpile` "IR printed as Rust…"; the fixture rows), the dependency arrows; `README.md` lines 298 and 318; `examples/buck/README.md:27-28` ("compiled").
**Where**: `CLAUDE.md`
**Depends on**: T38
**Reuses**: `ARCHITECTURE.md` as T34 left it
**Requirement**: IR-13
**Executor**: Sonnet

**Done when**:

- [x] `grep -nEi 'interpreter|two backends|both backends' CLAUDE.md ARCHITECTURE.md README.md` prints nothing
- [x] `cargo test -p piperine-repository-guards --test boundaries --test structure` passes (`instructions_list_the_kept_crates`)

**Tests**: none
**Gate**: Guards

**Commit**: `docs: CLAUDE.md and README.md describe one compiled path`

---

### T40: GAPS, ROADMAP and STATE state the result

**What**: `GAPS.md`: §1 rows (`the compiled design`: everything the checker accepts; analyses from a host; digital and mixed-signal without "on the Rust backend only"), the evidence line 18, §4.7 renamed "The compiled design" without the interpreter bullet, V21 without "and on the interpreter", U2 ("No second implementation of digital or mixed-signal behaviour: tested against the spec's values, `examples/buck/SPEC.md`, and the event engine for a fused run"), U9 ("One implementation of every function. The interpreter and the bit-for-bit comparison with it were removed by `interpreter-removal`; ngspice parity, the partials verifier, closed forms and goldens hold the compiled path. Owner `conformance`"), the counts line; `ROADMAP.md`: the feature in the v1 order after `digital-performance` and its row; `.specs/STATE.md`: the MD of T2 marked delivered and a handoff entry; the spec's traceability set to Verified is left to the Verifier.
**Where**: `GAPS.md`
**Depends on**: T39
**Reuses**: spec.md IR-P4 AC 6
**Requirement**: IR-11
**Executor**: Sonnet

**Done when**:

- [x] `Run docs` prints `DOCUMENTS HAVE ONE PATH`; `Run gone` prints `INTERPRETER CRATE GONE`
- [x] `cargo test -p piperine-repository-guards` passes

**Tests**: none
**Gate**: Guards

**Commit**: `docs: GAPS, ROADMAP and STATE after the interpreter left`

---

### T41: The full gate, once

**What**: Run the Build gate of "Gate Check Commands" in full: the build with zero warnings, the four `--no-run` lines, `cargo test --workspace`, parity with ngspice (`--nocapture`), the buck targets by name, the twins, `Run py`, then `check_proofs.py interpreter-removal`. Fix nothing by moving a number: a failure goes back to the task that owns its cause.
**Where**: `.specs/features/interpreter-removal/proofs.md`
**Depends on**: None (the phase before it is complete)
**Reuses**: `examples/buck/README.md`
**Requirement**: IR-09
**Executor**: Opus

**Done when**:

- [ ] Every command passes; `proofs.md` is green at `HEAD` with a clean tree
- [ ] The run time per crate is written into the after table of `suite-report.md` in a `test(guards)` commit of its own if the census guard needs it
- [ ] No tolerance, golden or Book value differs from the base: `git diff <base> -- crates/piperine-parity/src/contract.rs tests/e2e` shows the `backend` label and four comment headers only

**Tests**: none
**Gate**: Build

**Commit**: `docs(specs): interpreter-removal final gate`

---

### T42: Republish the Book and hand it to the user

**What**: Build the Book, republish the Book artifact (slug in the project's notes), and stop for the user's Book review before the merge. The Spec and ABI artifacts are not republished: `docs/spec/` and `docs/abi/` did not change (verify with `git diff <base> --stat -- docs/spec docs/abi`; republish the one that did).
**Where**: `.specs/features/interpreter-removal/tasks.md`
**Depends on**: T41
**Reuses**: the docs-artifacts rule of the project
**Requirement**: IR-14
**Executor**: Sonnet

**Done when**:

- [x] The artifact's version and link are written in `## Handoff`
- [x] The Handoff says: waiting for the user's Book review; decisions A1 to A13 listed for the user's review; nothing is merged or pushed to `main` by the agent

**Tests**: none
**Gate**: Quick

**Commit**: `docs(specs): interpreter-removal handed to the user's Book review`

---

## Checks

One check per acceptance criterion of spec.md, in its order. A grep line prints its marker only when the search finds nothing.

**C1** - The directory and the workspace members of the crate are gone. (IR-01, IR-P1 AC 1)
Proof: run boundaries | test workspace_shape::default_members_are_the_green_crates ... ok

**C2** - No file outside `.specs/` names the crate. (IR-01, IR-P1 AC 2)
Proof: run gone | INTERPRETER CRATE GONE

**C3** - The workspace builds with zero warnings. (IR-01, IR-P1 AC 3)
Proof: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`

**C4** - Every guard passes with no row for the crate. (IR-02, IR-P1 AC 4)
Proof: `cargo test -p piperine-repository-guards`

**C5** - The host library exports no backend type, selection, field or variant. (IR-03, IR-P2 AC 1)
Proof: run surface | NO BACKEND SURFACE

**C6** - `piperine run` opens with `run <name>: <analysis>, top <Top>`. (IR-04, IR-P2 AC 2)
Proof: run cli | test run::run_prints_header_records_blank_line_and_table ... ok

**C7** - `piperine info` opens with `info <name>: top <Top>`. (IR-04, IR-P2 AC 2)
Proof: run cli | test info::info_prints_params_ports_and_streams ... ok

**C8** - `--backend` is an unknown argument, exit 2. (IR-04, IR-P2 AC 3)
Proof: run cli | test run::the_backend_flag_is_an_unknown_argument ... ok

**C9** - A run key `backend` is `P0010`, an unknown key. (IR-04, IR-P2 AC 4)
Proof: run apilib | test request::tests::a_run_key_named_backend_is_an_unknown_key ... ok

**C10** - The Python keyword `backend` is `P0010`. (IR-05, IR-P2 AC 5)
Proof: run py | test_session.py::test_the_backend_keyword_is_an_unknown_keyword PASSED

**C11** - `PIPERINE_BACKEND` changes nothing. (IR-04, IR-P2 AC 6)
Proof: run cli | test run::the_backend_variable_changes_nothing ... ok

**C12** - The Python package and its surface table hold no backend. (IR-05, IR-P2 AC 7)
Proof: run pysurface | NO PYTHON BACKEND

**C13** - `piperine build` prints `compiled` or `cached` and no `interp` line. (IR-04, IR-P2 AC 8)
Proof: run cli | test commands::build_prints_one_line_per_run ... ok

**C14** - A missing compiler is named, with no interpreter in the text. (IR-06, IR-P2 AC 9)
Proof: run compile | test rustc::a_missing_compiler_is_named_with_how_to_provide_one ... ok

**C15** - A run that is not fused names one of three reasons. (IR-03, IR-P2 AC 10)
Proof: run apisession | test fusion::each_reason_a_run_is_not_fused_is_named ... ok

**C16** - `describe` shows derived params of every type from the compiled design. (IR-07, IR-P3 AC 1)
Proof: run apisession | test session::describing_a_request_shows_the_values_a_run_derives_of_every_param_type ... ok

**C17** - `describe` with no param set builds nothing. (IR-07, IR-P3 AC 2)
Proof: run apisession | test session::describing_a_request_that_sets_no_param_builds_nothing ... ok

**C18** - `Evaluated` is gone and no `Option` of a `Derive` is left. (IR-07, IR-P3 AC 3)
Proof: run surface | NO BACKEND SURFACE

**C19** - A derive of a design that was not compiled is `E0802` and names no backend. (IR-07, IR-P3 AC 4)
Proof: run apilib | test params::tests::a_derive_of_a_design_that_was_not_compiled_is_e0802 ... ok

**C20** - A host set recomputes its derived params through the compiled design. (IR-07, IR-P3 AC 5)
Proof: run apihost | test derived::a_method_call_placement_derives_through_a_param_flag ... ok

**C21** - The ledger has a decided row for every test touched. (IR-08, IR-P4 AC 1)
Proof: run coverage | COVERAGE LEDGER COMPLETE

**C22** - The shape of a body is asserted on the plan. (IR-08, IR-P4 AC 2)
Proof: run plan | test body_shape::pins_come_in_the_declared_order ... ok

**C23** - The limit site is asserted on the compiled diode by hand-written values. (IR-08, IR-P4 AC 2)
Proof: run transpile | test limit_site::old_is_seed_or_last_by_age_and_static ... ok

**C24** - The parity tests keep their ngspice assertions on the compiled design. (IR-09, IR-P4 AC 3)
Proof: run twins | TWINS AGREE WITH NGSPICE

**C25** - The 23 twins each keep their parity tests. (IR-09, IR-P4 AC 4)
Proof: run ledger | test the_parity_oracles_are_not_reduced ... ok

**C26** - Every proof of another feature names a test that exists or is retired on record. (IR-10, IR-P4 AC 5)
Proof: run ledger | test every_proof_names_a_test_that_exists ... ok

**C27** - Every retirement is recorded. (IR-10, IR-P4 AC 5)
Proof: run ledger | test every_retired_check_is_recorded ... ok

**C28** - GAPS states the hole that is left. (IR-11, IR-P4 AC 6)
Proof: run docs | DOCUMENTS HAVE ONE PATH

**C29** - The Book holds no backend choice and no interpreter. (IR-12, IR-P5 AC 1)
Proof: run booktext | BOOK HAS ONE PATH

**C30** - Every command-line listing of the Book is what the binary prints. (IR-12, IR-P5 AC 2)
Proof: run clibook | test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

**C31** - Every block of the Book has its inventory row. (IR-12, IR-P5 AC 3)
Proof: run book | test inventory_guard::every_block_of_the_book_has_one_row ... ok

**C32** - Every claim row is a sentence of its chapter. (IR-12, IR-P5 AC 3)
Proof: run book | test claims_guard::every_claim_row_is_a_sentence_of_its_chapter ... ok

**C33** - The architecture document names eleven steps and no interpreter. (IR-13, IR-P5 AC 4)
Proof: run structure | test the_architecture_document_names_every_step_and_owner ... ok

**C34** - CLAUDE.md, ARCHITECTURE.md, README.md, GAPS.md and STATE.md describe one path. (IR-11, IR-13, IR-P5 AC 4, AC 5)
Proof: run docs | DOCUMENTS HAVE ONE PATH

**C35** - The Book artifact is republished and the user reviews the Book before the merge. (IR-14, IR-P5 AC 6)
Proof: walk - the Handoff of T42 names the artifact version and the user's review

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** T12 - `parity::backend::the_rust_bench_runs_loaded_modules` asserted that `Bench::load` stays the interpreter; with the default compiled that line asserts `Backend::Rust` ("`load` compiles"), its subject being the choice of a backend; T13 deletes `backend()` and the line with it.
**T33 to T40 (Sonnet executor, 2026-12-10):**
- T33 amended after its first commit: the repoint map T33 also retires or replaces the proofs of the Run lines `interp`, `frozen`, `circuit`, `lib`, `partials`, `limit`, `shape`, `stim`, `terms`; the historic features' `**Build**` lines, `Proof: cargo build` lines and unused `**Run X**` lines lost `-p piperine-interpreter` (or the line) in T34's commit, so the proof ledger needs no allowance row and `Run gone` is clean. The `digital_bench` report fixture that T29 left not compiling (`plan` is no longer an `Option`) is fixed in T33's commit.
- T34 also removed the crate row of CLAUDE.md (the guard `instructions_list_the_kept_crates` reads it; T39 did the rest), the row of the successor test `the_level_nodes_are_refused_by_name` of `suite_hygiene` (the test was in `frozen.rs`), and gave two items that became test-only a `kept:` verdict (`RawDeviceType::made_by`, `BodyPlan::shared_shape`).
- T35: the two `about` lines of `check` and `build` in `cli.rs` lost the word backend (help text; no test pinned them).
- T36: three tests renamed (map T36). Left on purpose, named in the report: assertions that the removed `--backend`, `PIPERINE_BACKEND` and `backend` key are refused, the stage `backend`, and the assertions that a failure text holds no `interp` (`rustc.rs`, `session.rs`, `commands.rs`, `params.rs`).
- T37: the `Rust backend` sentence of `compiler~931761f9` is kept word for word as the task says, so the grep finds that one line. Three new prose rows (`compiler~a97392bb`, `structure~69c2ac4e`, `structure~b36e538e`).
- T38: the claim `host~4e546992` has no flagged sentence left, so its row is removed and not re-pinned.
- T40: the closure-comparison defect of T8 is a row of GAPS section 4.7, owner `ir-rust`; not reachable from source (the checker says `P0001` or `E0180`), reachable from a hand-built IR only.
- The guards census was re-pinned after T36 and after T37 to T39 in their own `test(guards)` commits.
**Dispatched:** none
**Walked:** none

---

### T42 (2026-12-10)

- The Book artifact is republished: version `1796896103-4b62`, https://claude.ai/artifact/6nvqf1rKtF3TteqjEv6z26. `docs/spec/` and `docs/abi/` did not change, so the Spec and ABI artifacts are not republished.
- The user let the merge go ahead before the Book review ("O book eu reviso amanhã... Como é só documentação, não impede o merge ok?"); the Book review stays open, and what it finds lands as later docs commits.
- Decisions A1 to A13 stay listed in the spec for the user's review.

## Phase Execution Map

```
Phase 1 → Phase 2 → ... → Phase 11

Phase 1:  T1 → T2
Phase 2:  T3 → T4 → T5 → T6 → T7 → T8 → T9 → T10 → T11
Phase 3:  T12 → T13 → T14
Phase 4:  T15 → T16 → T17 → T18 → T19
Phase 5:  T20 → T21 → T22 → T23
Phase 6:  T24 → T25
Phase 7:  T26 → T27 → T28 → T29 → T30 → T31 → T32
Phase 8:  T33 → T34
Phase 9:  T35 → T36
Phase 10: T37 → T38 → T39 → T40
Phase 11: T41 → T42
```

Execution is strictly sequential: one lane, one worker at a time. Batches of whole phases: {1, 2}, {3, 4}, {5, 6}, {7}, {8, 9, 10}, {11}.

## Task Granularity Check

Each task is one test file moved, one surface removed, or one document. The tasks whose change is a single compile unit across files (T13, T21, T25, T26, T29, T30) name their first file in `Where` and the rest in `What`: a field or a format string cannot leave in two commits that both build. T21 is the largest by lines (51 listings) and is one mechanical edit held by one test.

## Diagram-Definition Cross-Check

Inside a phase every task depends on the task before it, and the diagrams are chains in the same order. The first task of a phase depends on the phase before it being complete. No dependency points to a later phase.

## Test Co-location Validation

| Tasks | Layer | Matrix requires | Task says |
| ----- | ----- | --------------- | --------- |
| T3 to T10, T12, T13, T15 to T18, T26 | tests of plan, transpile, parity, api, cli | integration (unit for T9) | integration / unit: the task is the test |
| T20, T21, T27 to T31 | command line, host library, transpile errors | unit + integration | the new and re-pinned tests are in the task |
| T22, T24, T37, T38 | Book | listing and claim tests | the rows and citing tests are in the task |
| T25 | Python host | integration (installed package) | in the task |
| T1, T2, T11, T14, T19, T23, T32 to T36, T39 to T42 | ledger, decisions, guards data, manifests, comments, documents | none | none: build gate and guards |

### Handoff notes of T13 to T26 (Sonnet executor)

- T14: the frozen ir-rust `Run backend` line (`backend::`) no longer selects the moved parity test `bench_library::the_rust_bench_runs_loaded_modules`; an allowance row in `allowances/proof_ledger.tsv` holds it.
- T15 to T19: a test of the interpreter or of the choice is removed only when its subject was the interpreter; each removed test has a `removed:` row in `coverage.tsv`. Three analyses/grid tests lost `_on_both_backends`.
- T18: `tests/commands/process.rs` lost its `PIPERINE_BACKEND` handling in T18 (the harness), the rest of T20 follows in T20.
- T20/T21: the first line of `run` and `info` kept `, backend <name>` through T20 so that every task's gate stays green; T21 removed it.
- T24: `test_session.py` compared a list with a tuple of columns and failed before this task; fixed with `tuple(...)`. The Book's block-count assertion is 367.
- T25: `RequestKeys.COMMAND_LINE_ONLY` lists `backend` until the Rust field leaves in T30; `src/session.rs` of the Python host reads `Settings::from_environment()` and leaves the run key to `Session::open`.
- T26: `FusionSession::open_interpreted` keeps the one fusion test that still asks for the interpreter until T28.
- Guards re-pin after T24 to T26: census rows of `piperine-api` and `piperine-parity` (no task of its own).

### Handoff notes of T27 to T32 (Opus executor)

- T27: `Session::derive_of(Option<&Compiled>)` gives `&Underived` when nothing was compiled; after T29 only `describe` uses it. `params::tests::the_interpreter_refuses_a_set_others_derive_from` is retired in host-ii C81 (its claim named `--backend rust`); `describe` no longer reads `spec.backend`.
- T28: `FusionRunReport::of` kept its `Option`s for one commit (the session still held `Option<Compiled>`); T29 made it take the plan and the report by value and `FusionRunReport::plan` a `FusionReport`, as no digital_bench caller builds a report without a plan. The timed benchmark case of `digital_bench` was not run (release, alone on the machine; another lane was timing its bench): the other 16 tests of the target pass.
- T29: between T29 and T30 the run key `backend` was read and ignored (the session no longer chose by it); T30 made it an unknown key.
- T30: `Run surface` still hits one line, `tests/book/inventory.tsv` claim `host~4e546992`, which mirrors the Book's host chapter sentence on `RuntimeSelection`; the Book and its row change together in T38 (design.md "Documents"), so `NO BACKEND SURFACE` prints after T38. `Run pysurface` matched `class BackendError` (kept by A2): its regex is now `class Backend\b`. `coverage_check.py` reads a Python `def` as well as a Rust `fn` (three Python rows of T25 failed it). The python-host proof `run api | the_selected_backend_is_...` has no `test ` prefix, so `repoint` did not retire it; the proof_ledger guard passes.
- T31: `repoint` put a replaced proof on the first run of the survivor's target by name, whatever its filter (`run rustc` became `run abisrc`, filter `abi_source::`); fixed in its own commit `fix(guards): repoint keeps a proof on a run that selects it` before T31, with a unit test. The `no interp` assertion of `a_missing_compiler_is_named_with_how_to_provide_one` leaves out the path looked at, which is the test's temporary directory (here under `/var/tmp/piperine-tmp-interp`).
- T32: the census rows of `piperine-api`, `piperine-cli`, `piperine-repository-guards` and `piperine-transpile`, the two difference rows that moved, two words of the dictionary (`provide`, `underived`), two `uncited_tests.tsv` rows of removed settings tests and the stale nearest-test name of one; `test_only_items.tsv` and `single_implementor_traits.tsv` needed no row (`Derive` and `Modules` are not listed by the guard).
