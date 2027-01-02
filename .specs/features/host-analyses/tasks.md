# Host Analyses Tasks

## Execution Protocol (MANDATORY - do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the per-task cycle, check_proofs, the Verifier and the gates, with the one change the user fixed for this feature (below): lanes write without cargo and one lane builds.

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/host-analyses/design.md`
**Spec**: `.specs/features/host-analyses/spec.md`
**Status**: Draft - the spec was approved 2026-11-18 and refined 2026-12-22; this breakdown waits for the user's approval and for the answers to Questions A and B of the spec
**Starts**: after `spec-closure` and `spice-models` are on `main` and after phase 0 ("the host core") and phase 1 (its contract) of `sweeps-montecarlo-optimization` are on the branch this one is cut from (`design.md`, "Shared with the sibling")
**Worktree**: `/home/keslarek/Git/piperine-host-analyses`, branch `feature/host-analyses`, cut from that `main`. `CARGO_TARGET_DIR=/var/tmp/piperine-target-host-analyses CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, `PIPERINE_CACHE_DIR=/var/tmp/piperine-cache-host-analyses`, every cargo run under `nice` and `systemd-run --user --scope -p CPUQuota=300%`.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run api**: `cargo test -p piperine-api --lib`
**Run analyses**: `cargo test -p piperine-api --test analyses`
**Run session**: `cargo test -p piperine-api --test session`
**Run solver**: `cargo test -p piperine-solver --test analyses`
**Run cli**: `cargo test -p piperine-cli --test commands`
**Run twins**: `cargo test -p piperine-cli --test twins`
**Run parity**: `cargo test -p piperine-parity --test parity -- sp:: fourier::`
**Run py**: `rm -f /var/tmp/piperine-host-analyses-wheels/*.whl && CARGO_TARGET_DIR=/var/tmp/piperine-target-host-analyses-python CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 /var/tmp/piperine-python-venv/bin/maturin build --profile dev --manifest-path /home/keslarek/Git/piperine-host-analyses/crates/piperine-python/Cargo.toml --features python -o /var/tmp/piperine-host-analyses-wheels && /var/tmp/piperine-python-venv/bin/pip install --force-reinstall --no-deps /var/tmp/piperine-host-analyses-wheels/*.whl && cd /var/tmp && /var/tmp/piperine-python-venv/bin/pytest -v -p no:cacheprovider --ignore=/home/keslarek/Git/piperine-host-analyses/crates/piperine-python/tests/test_setup.py /home/keslarek/Git/piperine-host-analyses/crates/piperine-python/tests`
**Run book**: `cargo test -p piperine --test book`

## Execution model (fixed by the user, 2026-12-22)

- **Sonnet implements, Opus verifies.** After three failed verifications of one task, Opus takes the task over. There is no Fable phase: the end review (T37) is Opus's.
- **Phase 1 is one lane and builds.** It lands the contract of `design.md` ("The contract") and ends with the build and the touched targets (T6). No lane of phase 2 opens before T6 is green.
- **Phase 2 is nine lanes with disjoint files. A lane writes its whole batch and runs no cargo.** It commits one task per commit in its own worktree (`/home/keslarek/Git/piperine-host-analyses-<lane>`, a branch `host-analyses/<lane>` cut from T6's head). Its only checks are reading and `python3 ~/.claude/skills/tlc-spec-driven/scripts/check_commit.py`.
- **Phase 3 is the one merge and build lane.** It merges the nine branches, builds once, runs each `Run` line once, and sends each failure back to its lane's owner as a fix round. Verifiers and fix rounds come after the build, never before.
- **The full gate runs once**, in T38: the Build line with the `--no-run` lines of `examples/buck/README.md`, `cargo test --workspace` once, the buck stage. A rerun reruns only what failed.
- **Rules every lane brief carries**: no `git stash`, no `reset --hard`, no force-push; never kill a process the lane did not start, never a parent PID; no new test target (tests are modules of the targets named here); no tolerance outside `ToleranceContract`, and none added; no free function, no macro, a doc comment on every item; a file outside the lane's list is not edited: the lane stops and reports.

**The names of the day.** `spec-closure` phase 10 and the sibling's phase 0 land before this feature and rename things this plan names as they were on 2026-12-22 (`ApiProject` becomes `Project`, `Session::run` takes `&mut dyn RunSink`, the request module may become `run_keys.rs`). T1 writes the map in `baseline.md`; where a task's `Where` names a file that moved, the file of `baseline.md` is meant.

**Tasks an answer changes.** Question A other than (b): T8, T13 (check C8). Question B other than (a): T27, T28 (checks C36, C37).

---

## Test Coverage Matrix

> From `CLAUDE.md` (zero warnings; tests are modules of existing targets; no hand-kept list; never weaken an assertion), `crates/piperine-repository-guards/data/target_plan.tsv` (no new target) and the spec's oracles (`design.md`, "Oracles").

| Code layer | Required test type | Coverage expectation | Location pattern | Run command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Request keys and rules (`piperine-api` `request`) | unit | every key, default and refusal of the spec, by code and by the names the message carries | `#[cfg(test)]` of `crates/piperine-api/src/request.rs` | `Run api` |
| `Fourier`, `Table::scattering`, `Table::fourier`, `FourierWindow` | unit + integration | exact values of `design.md` "Oracles"; every refusal | `crates/piperine-api/tests/analyses/fourier.rs`, inline `#[cfg(test)]` | `Run analyses`, `Run api` |
| `sp` run, flow terms | integration over MSL source | closed forms of `design.md`; every refusal | `crates/piperine-api/tests/analyses/{scattering,flow_terms}.rs` | `Run analyses` |
| `RunOutcome`, metadata | integration | each section before and after a run; every listed path prints | `crates/piperine-api/tests/session/{outcome,metadata}.rs` | `Run session` |
| Solver (`sp`, terms) | unit + integration | closed forms; the failure's text | `crates/piperine-solver/tests/analyses/{flow_terms,scattering_fault}.rs`, inline tests of `sp.rs` | `Run solver` |
| Command line | integration (child process) | header, table, blocks, refusals, exit codes | `crates/piperine-cli/tests/commands/{analyses,info}.rs` | `Run cli`, `Run twins` |
| Python host | installed-package pytest | each bound member; the surface and matrix gates | `crates/piperine-python/tests/test_host_analyses.py` | `Run py` |
| Parity | ngspice | `ToleranceContract` classes of `design.md` | `crates/piperine-parity/tests/parity/{sp,fourier}.rs` | `Run parity` |
| Book and documents | listing tests + guards | each listing held to the binary; one inventory row each | `tests/book/{cli,host}.rs` | `Run book` |

## Gate Check Commands

| Gate | When | Commands |
| ---- | ---- | -------- |
| lane | each task of phase 2 | none: no cargo in a lane. `check_commit.py --message` before each commit |
| phase | T6, T31, T32, T33, T36 | the Build line, then the `Run` lines of the targets the phase touched |
| full | T38, once | the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace`; the buck stage of that README; `Run py`; `check_proofs.py host-analyses`; `validate_verification.py host-analyses` |

---

## Execution Plan


### Phase 1: Preconditions and contract (one lane, serial, builds at T6)

Everything two lanes would otherwise both edit: the request module, `session.rs`, `lib.rs`, the flag table, the Python keyword list, the `mod` lines of the test targets and the scaffold files. After T6 no lane edits those files.

```
T1 -> T2
T2 -> T3
T2 -> T4
T4 -> T5
T3 -> T6
T5 -> T6
```

### Phase 2: The lanes (nine, parallel, no cargo)

Each lane starts from T6's head. An arrow is two tasks of one lane on one file; tasks with no arrow in a lane are still written in number order.

```
T7 -> T8
T12 -> T13
T16 -> T17
T17 -> T18
T18 -> T19
T23 -> T24
T25 -> T26
T27 -> T28
```


| Lane | Tasks | Files (only this lane edits them after T6) | Can start before the sibling's phase 0 |
| ---- | ----- | ------------------------------------------ | --------------------------------------- |
| solver | T7 to T11 | `crates/piperine-solver/src/analyses/{sp,ac,finite_difference_sensitivity}.rs`, `src/analyses/transient/`, `src/protocol/{step,sides}.rs`, `src/circuit/result.rs`, `crates/piperine-analog-solver/src/` (the `AnalogSide` implementation), `crates/piperine-solver/tests/analyses/{flow_terms,scattering_fault}.rs`, `crates/piperine-device-fixtures/src/` | all but T9 |
| api-sp | T12, T13 | `crates/piperine-api/src/table/scattering.rs`, `src/session/scattering.rs`, `tests/analyses/scattering.rs` | no |
| api-fourier | T14, T15 | `crates/piperine-api/src/fourier.rs`, `src/table/harmonics.rs`, `tests/analyses/fourier.rs` (the library tests) | T14 yes |
| api-records | T16 to T19 | `crates/piperine-api/src/session/{fourier_window,transient,periodic,frequency,sensitivity}.rs`, `src/{recorder,probe,table}.rs`, `tests/analyses/{fourier_runs,flow_terms}.rs` | no |
| api-metadata | T20 | `crates/piperine-api/src/metadata.rs`, `tests/session/metadata.rs` | no |
| cli | T21, T22 | `crates/piperine-cli/src/commands/{run,info}.rs`, `src/render/`, `tests/commands/{analyses,info}.rs` | no |
| python | T23, T24 | `crates/piperine-python/src/{session,analyses,metadata,table,lib}.rs`, `python/piperine/`, `tests/test_host_analyses.py`, `tests/{host_surface,api_cases}.tsv` and the pytest files that read the removed getters | no |
| parity | T25 to T28 | `tests/e2e/twins/{sp_lpf,four_grid}.*` (and `four_diode.msl` only if T1 found it missing), `crates/piperine-parity/tests/parity/{sp,fourier}.rs`, `crates/piperine-parity/src/spice/harmonics.rs` | T25, T27 yes |
| docs | T29, T30 | `docs/spec/`, `GAPS.md`, `ROADMAP.md` | T29 yes |

`tests/analyses/fourier.rs` holds the library tests (lane api-fourier) and `tests/analyses/fourier_runs.rs` the run tests (lane api-records): two files, so the two lanes do not meet. T5 creates both with their `mod` lines.

**Merge order in T31**: solver, api-fourier, api-sp, api-records, api-metadata, cli, python, parity, docs. No two lanes edit one file, so the order only fixes the history.

### Phase 3: Merge and build (one lane)

The first cargo run since T6.

```
T31 -> T32
T31 -> T33
```

### Phase 4: The Book (one lane, after the build)

The listings are held to the built binary, so the Book follows the build. Ends with the user's Book review.

```
T34 -> T36
T35 -> T36
```

### Phase 5: Verification and close

Opus verifies; the full gate runs once.

```
T37 -> T38
```


---

## Task Breakdown


### Phase 1: Preconditions and contract (one lane, serial, builds at T6)


#### T1: The census of what is on `main`

**What**: Write `baseline.md`: (0) the head this feature is cut from and whether it holds the sibling's phases 0 and 1; (1) each row of the spec's "Delivered before this feature" confirmed on `main` by its test passing (T53, T731, T407, T382, T423) or reported missing; (2) the names of the day: the request module's files, `Project`/`Verdict`, the signature of `Session::run`, the test helpers of `tests/analyses/analyses.rs` and `tests/session/metadata.rs`; (3) where `docs/spec/` lists run keys; (4) `ngspice --version` and one `sp` run of the deck of `design.md`; (5) the count of call sites of the four getters (`git grep -nE '\.(noise_report|run_timing|fusion_report)\(\)|session.*\.statistics\(\)'`); (6) whether `four_diode.msl` exists; (7) the bytes of every `tests/e2e/twins/*.stdout` (`sha256sum`), the reference for C71. A missing row of (1) stops the feature and is reported; it is not worked around.

**Where**: `.specs/features/host-analyses/baseline.md`
**Also touches**: nothing else
**Depends on**: None
**Requirement**: HAN-09, HAN-11 (delivered rows confirmed)
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `baseline.md` has the eight sections, each with the command that produced it
- [ ] every delivered row is confirmed or the task stopped

**Tests**: the existing tests of the delivered rows pass: `cargo test -p piperine-api --test session operating_point_lets` and the two `spec-closure` tests named in the spec's table
**Gate**: phase (the three test commands above)

**Commit**: `docs(specs): the census of main before host-analyses`

---


#### T2: `RunOutcome` replaces the four getters

**What**: Add `outcome.rs` with `RunOutcome` and `RunOutcome::fourier_of` as `design.md` writes them; `Session` keeps one field `outcome` in place of `noise_report`, `statistics`, `run_timing`, `fusion`; add `Session::outcome`; remove `Session::noise_report`, `statistics`, `run_timing`, `fusion_report`; move every call site of section (5) of `baseline.md` (the command line, the parity crate, the tests of `piperine-api`, `tests/scenarios.rs`, `tests/book/support/followed.rs`). The PyO3 layer is moved only as far as it compiles (it reads `outcome()` and still exposes its two members); T3 changes the Python surface.

**Where**: `crates/piperine-api/src/outcome.rs`
**Also touches**: `crates/piperine-api/src/session.rs`, `src/lib.rs`, the runners under `src/session/`, every call site of the census, `crates/piperine-api/tests/session/outcome.rs` (new module; its `mod` line)
**Depends on**: T1
**Requirement**: HAN-13
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C56 (HAN-13 AC 1): `outcome::a_session_gives_one_outcome_with_its_five_sections` passes (run session)
- [ ] C57 (HAN-13 AC 2): `outcome::before_a_run_the_outcome_holds_only_the_fusion_report` passes: `noise` and `statistics` and `timing` are `None`, `fourier` is empty, `fusion` equals the report of the open
- [ ] C58 (HAN-13 AC 3): `outcome::a_noise_run_and_a_transient_fill_their_sections` passes: after a noise run of the twin `noise_rc` (or the noise design the session tests already use) `outcome().noise` is `Some` and its totals equal `Table::summary` of it; after a transient of `tran_rc`, `outcome().statistics` is `Some` with `accepted > 0` and `outcome().timing` is `Some`
- [ ] C59 (HAN-13 AC 4): the four getters are gone from `session.rs`

**Tests**: three tests in `tests/session/outcome.rs` with the values above; every existing test that read a getter reads the outcome and keeps its assertions unchanged
**Gate**: built and run in T6

**Commit**: `refactor(api): one RunOutcome replaces the four getters of a session`

---


#### T3: The Python host reads the outcome

**What**: `Session.outcome` (a property) returning `Outcome` with `noise` and `statistics` (and `fourier`, an empty mapping until T23); remove `Session.noise_report` and `Session.statistics`; move the pytest files that read them (`test_statistics.py`, the noise tests of `test_analyses.py`, any other the census lists) to `session.outcome`, assertions unchanged; update the rows of `host_surface.tsv` and `api_cases.tsv`: `Session::outcome`, `RunOutcome` and its fields bound; `RunOutcome.timing` and `RunOutcome.fusion` exceptions with the reasons the two getters had; the four removed rows deleted.

**Where**: `crates/piperine-python/python/piperine/session.py`
**Also touches**: `crates/piperine-python/src/session.rs`, `python/piperine/{__init__.py,_piperine.pyi}`, `tests/{host_surface,api_cases}.tsv`, the pytest files named
**Depends on**: T2
**Requirement**: HAN-15, HAN-13
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C68 (HAN-15 AC 5, first half): `test_the_checked_in_table_covers_the_installed_host_surface` passes in T6's wheel run

**Tests**: the moved pytest tests, unchanged in what they assert; the surface and matrix gates
**Gate**: built and run in T6 (`Run py`)

**Commit**: `refactor(python): a session's outcome replaces its two report members`

---


#### T4: The request contract: `sp`, `ports`, `z0`, `fourier`, `harmonics`

**What**: In the request module: `RequestAnalysis::Sp`, `NAMES` of ten, `FourierRequest`, `RunSpec::fourier`; the four keys in `Keys`, `RUN_KEYS`, `ANALYSIS_KEYS` (`ports`, `z0`), `RequestOverrides`, the run-table reader, `Rules::reads` (an `sp` row; the `disto` sentence), a reader `Rules::scattering`, and the `fourier` rules in `Rules::check_options` (design, "Failures"). The flags `--ports`, `--z0`, `--fourier`, `--harmonics` as `ArgumentRow`s with their mapping; the Python keywords `ports`, `z0`, `fourier`, `harmonics`. `Session::analysis` gains the `Sp` arm calling `ScatteringRunner` (T5's scaffold).

**Where**: `crates/piperine-api/src/request.rs`
**Also touches**: `crates/piperine-api/src/request/{rules,overrides,run_table}.rs`, `src/session.rs` (one arm), `crates/piperine-cli/src/cli.rs`, `crates/piperine-python/src/request.rs`, `crates/piperine-python/python/piperine/session.py` (keywords)
**Depends on**: T2
**Requirement**: HAN-01, HAN-02, HAN-05, HAN-06, HAN-08
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C2 (HAN-01 AC 2): `request::tests::one_z0_is_used_for_every_port`: `ports = ["a", "b", "c"]`, `z0 = 75` reads as `z0: [75.0, 75.0, 75.0]`
- [ ] C3 (HAN-01 AC 3): `request::tests::a_z0_list_gives_each_port_its_own`: `z0 = [50, 75]` with two ports reads as `[50.0, 75.0]`
- [ ] C4 (HAN-01 AC 4): `request::tests::z0_not_given_is_50_for_every_port`
- [ ] C9 (HAN-02 AC 9): `request::tests::sp_without_ports_is_p0010`: absent and `[]`, each `P0010` whose message holds `ports` and `sp`
- [ ] C13 (HAN-02 AC 13): `request::tests::a_z0_not_positive_or_of_the_wrong_length_is_p0010`: `0`, `-50`, `[50, 0]`, and `[50, 75, 100]` with two ports
- [ ] C14 (HAN-02 AC 14): `request::tests::a_key_sp_does_not_read_is_p0010`: `stop`, `sweep`, `plot`, each naming the key and `sp`
- [ ] C24 (HAN-05 AC 5): `request::tests::harmonics_not_given_is_9`
- [ ] C28 (HAN-06 AC 9): `request::tests::a_fourier_not_positive_or_harmonics_outside_1_to_99_is_p0010`: `fourier` 0 and -1; `harmonics` 0, 100 and 2.5
- [ ] C29 (HAN-06 AC 10): `request::tests::harmonics_without_fourier_is_p0010`, naming both keys
- [ ] C30 (HAN-06 AC 11): `request::tests::a_transient_shorter_than_one_period_is_p0010`: `stop = 5e-4`, `fourier = 1e3`; and `stop = 3e-3`, `from = 2.5e-3`; a run of exactly one period (`stop = 1e-3`) is accepted
- [ ] C31 (HAN-06 AC 12): `request::tests::a_fourier_period_longer_than_the_pss_period_is_p0010`: `period = 4e-6`, `fourier = 100e3`
- [ ] C32 (HAN-06 AC 13): `request::tests::fourier_on_another_analysis_is_p0010`: each of `op`, `dc`, `ac`, `tf`, `pz`, `sens`, `noise`, `sp`
- [ ] C42 (HAN-08 AC 5): `request::tests::disto_is_refused_naming_fourier`: `P0010` whose message holds `disto`, `fourier` and `pss`
- [ ] the flag rows have their tests beside the existing ones of `cli.rs`: `--ports in,out --ports x` gives `["in", "out", "x"]`; `--z0 50,75` gives `[50.0, 75.0]`

**Tests**: thirteen unit tests in the `tests` module of `request.rs`, named as above, each asserting the code and the names; two in `cli.rs`
**Gate**: built and run in T6 (`Run api`, `Run cli`)

**Commit**: `feat(api): the run keys of sp and fourier`

---


#### T5: The type contract and the scaffolds

**What**: Every remaining line of `design.md` "The contract": `fourier.rs` (`Fourier`, its two constants, `FourierTable`, `Harmonic`; `Fourier::of` refuses `P0001` "host-analyses T14"); `table/scattering.rs` and `table/harmonics.rs` (each with its module doc and its `mod` line in `table.rs`; the three `Table` methods are written by T12 and T15, and nothing calls them before T31); `RequestGrid::sweep(from, to)` in `request/grid.rs`, moved from `FrequencyRunner::sweep`, which now calls it; `session/scattering.rs` (`ScatteringRunner::new`, `solve` refusing `P0001` "host-analyses T13"); `session/fourier_window.rs` (the type, no behaviour); `Metadata::operating_point_variables` (filled by T20; here the field and `OperatingPointVariableInfo`, the list empty); the rename `Probe::Variable` to `Probe::OperatingPointVariable` everywhere; in the solver `TermRead`, `StepView::term_value` (answers `None`), `AnalogSide::term_value`, `FlowTerm`, `TransientStep::term_value`, `AcAnalysisStep::term_phasor`, `record_terms`, `AcSolver::with_terms`, `SensitivityAnalysisOptions::with_terms` (stored, not yet read); the exports of `lib.rs` and the solver's `prelude.rs`; the test modules and their `mod` lines, each file with its `//!` header and no test: `tests/analyses/{scattering,fourier,fourier_runs,flow_terms}.rs`, `crates/piperine-solver/tests/analyses/{flow_terms,scattering_fault}.rs`, `crates/piperine-parity/tests/parity/{sp,fourier}.rs`.

**Where**: `crates/piperine-api/src/fourier.rs`
**Also touches**: the files the What names, in `piperine-api`, `piperine-solver` and `piperine-parity`
**Depends on**: T4
**Requirement**: HAN-01, HAN-05, HAN-10, HAN-14 (shapes only)
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every signature of `design.md` "The contract" exists with its doc comment, character for character, except `Table::scattering`, `Table::fourier` and `Table::distortion` (T12, T15)
- [ ] `git grep -n 'host-analyses T1[34]'` lists exactly the scaffold refusals
- [ ] no test asserts a scaffold

**Tests**: the existing suites of the touched crates stay green (the rename and the new defaults change no behaviour): `Run api`, `Run session`, `Run solver`
**Gate**: built and run in T6

**Commit**: `feat(api): the shapes of the host analyses and their scaffolds`

---


#### T6: Phase 1 builds

**What**: Run the Build line and `Run api`, `Run session`, `Run analyses`, `Run solver`, `Run cli`, `Run py` once. Fix what fails in the task that owns it (a fix commit named for that task). Record the head in `baseline.md` as the lanes' base.

**Where**: `.specs/features/host-analyses/baseline.md`
**Also touches**: nothing else
**Depends on**: T3, T5
**Requirement**: HAN-13, HAN-15
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the Build line is green with zero warnings
- [ ] the six runs are green
- [ ] the head is recorded; the nine lane branches are cut from it

**Tests**: the six `Run` lines named in What, each once
**Gate**: phase

**Commit**: `docs(specs): the base of the host-analyses lanes`

---


### Phase 2: The lanes (nine, parallel, no cargo)


#### T7: An `sp` solve that fails names its frequency and port

**What**: `SpSolver::solve_sweep` maps an error of the solve of one frequency and one driven port to an error whose text is `sp at {frequency:e} Hz, port {number}: {cause}`. A device fixture that faults in the AC assembly (the one `pz_device_fault.rs` uses) drives the test.

**Where**: `crates/piperine-solver/src/analyses/sp.rs`
**Also touches**: `crates/piperine-solver/tests/analyses/scattering_fault.rs`
**Depends on**: T6
**Requirement**: HAN-02
**Lane**: solver
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C15 (HAN-02 AC 15): `scattering_fault::a_failed_solve_names_the_frequency_and_the_port` passes: a sweep of one point at 1e6 Hz over one port on a circuit holding `AcFault` fails, and the error's text holds `sp at 1e6 Hz`, `port 1` and the instance `bad1`

**Tests**: one integration test in `scattering_fault.rs` asserting the three substrings
**Gate**: lane: no cargo; built and run in T31

**Commit**: `fix(solver): an sp solve that fails names its frequency and port`

---


#### T8: A port terminates its node at the operating point

**What**: `SpSolver::new` solves the operating point with the conductance `1 / reference_impedance` from each port node to ground (Question A, option (b)); the module doc of `sp.rs` states the rule. Every existing test of `sp.rs` keeps its expected numbers; one that moves is reported with its closed form before it is re-pinned.

**Where**: `crates/piperine-solver/src/analyses/sp.rs`
**Also touches**: nothing else
**Depends on**: T7
**Requirement**: HAN-01
**Lane**: solver
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] an inline test `port_terminations_enter_the_operating_point`: a 1 mA current source into node `a`, 1 nF from `a` to ground, one port at `a` with 50 ohm: the operating point holds `v(a) = 0.05` (the file's own comparison helper)
- [ ] C8 is proven end to end by T13

**Tests**: one inline unit test in `sp.rs` with the value 0.05; the existing tests of the file unchanged
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(solver): an sp port terminates its node at the operating point`

---


#### T9: A step shows the flow of a term

**What**: `AnalogSide::term_value` on the analog solver's side reads `Assembly::term_value`; `StepView::term_value` reaches it through a `TermRead` built as `StepVariables` is; a transient with `record_terms` stores each term's value in its `TransientStep` (`TransientStep::term_value`), the `pss` orbit included. If `Assembly::term_value` is stale at an accepted step, evaluate the term at the accepted solution and report the cost.

**Where**: `crates/piperine-solver/src/protocol/step.rs`
**Also touches**: `crates/piperine-solver/src/protocol/sides.rs`, `src/circuit/result.rs`, `src/analyses/transient/`, the `AnalogSide` implementation in `crates/piperine-analog-solver/src/`, `crates/piperine-solver/tests/analyses/flow_terms.rs`
**Depends on**: T6
**Requirement**: HAN-14
**Lane**: solver
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `flow_terms::a_step_shows_the_flow_of_a_resistor`: a 1 V step into 1 kohm and 1.5915494309189535 nF (the `tran_rc` devices), `record_terms = [r1]`: at every accepted step `|i(r1) - (v(vin) - v(out)) / 1000| <= 1e-12`, read both through a `StepObserver` and through `TransientStep::term_value`
- [ ] a term that does not exist reads `None`

**Tests**: two integration tests in the solver's `flow_terms.rs` with the bound 1e-12 A (the equality is algebraic)
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(solver): a step shows the flow of a term`

---


#### T10: The phasor of a flow term in `ac`

**What**: `AcSolver::with_terms`: at each frequency, each term's phasor is the sum of `coefficient * unknown` over `Assembly::term_linearization(..).unknowns` at the operating point; `AcAnalysisStep::term_phasor` reads it.

**Where**: `crates/piperine-solver/src/analyses/ac.rs`
**Also touches**: `crates/piperine-solver/src/circuit/result.rs` (the step's storage), `crates/piperine-solver/tests/analyses/flow_terms.rs`
**Depends on**: T6
**Requirement**: HAN-14
**Lane**: solver
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `flow_terms::the_phasor_of_a_resistor_current_is_its_voltage_over_its_resistance`: the `ac_rc` devices (1 kohm, 1.5915494309189535 nF, AC 1), at 1e3, 1e5 and 1e7 Hz: `|i(r1) - (v(vin) - v(out)) / 1000| <= 1e-12 * |i(r1)|`; at 1e5 Hz `|i(r1)| = 7.0710678118654752e-4` and `arg = 45` degrees to 1e-9

**Tests**: one integration test with the values above
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(solver): the phasor of a flow term in an ac sweep`

---


#### T11: The sensitivity of a flow term

**What**: `SensitivityAnalysisOptions::with_terms`: for each param, `SensitivitySolver::solve` reads `term_value` at each of the two perturbed operating points it already solves and stores the central difference under the term's label.

**Where**: `crates/piperine-solver/src/analyses/finite_difference_sensitivity.rs`
**Also touches**: `crates/piperine-solver/tests/analyses/flow_terms.rs`
**Depends on**: T6
**Requirement**: HAN-14
**Lane**: solver
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `flow_terms::the_divider_current_sensitivities_match_their_closed_form`: 10 V, `r1` 1 kohm, `r2` 3 kohm: `get("i(r2)", "r1", "r") = -6.25e-7`, `get("i(r2)", "r2", "r") = -6.25e-7`, `get("i(r2)", "v1", "dc") = 2.5e-4`, each to a relative 1e-5 (the bound the neighbouring `divider_sensitivities_match_analytic_values` uses)

**Tests**: one integration test with the three values
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(solver): the sensitivity of a flow term`

---


#### T12: The S table

**What**: `Table::scattering(result)`: the column `freq`, then `mag(S<i><j>)` and `phase(S<i><j>)` for `i`, `j` over the ports in row-major order (`S<i>_<j>` when `port_count > 9`), magnitude `|S|`, phase in degrees.

**Where**: `crates/piperine-api/src/table/scattering.rs`
**Also touches**: nothing else
**Depends on**: T6
**Requirement**: HAN-01
**Lane**: api-sp
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C5 (HAN-01 AC 5): `table::scattering::tests::ten_ports_name_each_entry_with_an_underscore`: a result of 10 ports and one frequency gives 201 columns, the second `mag(S1_1)`, the last `phase(S10_10)`
- [ ] `table::scattering::tests::two_ports_give_their_eight_columns_in_row_major_order`: `S = [[0.5, 0.5j], [-0.25, 1]]` at 1e6 Hz gives the columns `freq, mag(S11), phase(S11), mag(S12), phase(S12), mag(S21), phase(S21), mag(S22), phase(S22)` and the row `1e6, 0.5, 0, 0.5, 90, 0.25, 180, 1, 0`

**Tests**: two inline unit tests with the values above
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(api): the table of an S-matrix`

---


#### T13: The `sp` run

**What**: `ScatteringRunner::solve`: resolve each `ports` entry as a `print` entry is; refuse what is not one analog node, `gnd`, and two entries on one node (design, "Failures"); build `SpOptions` with `RequestGrid::sweep` (T5); run `circuit.sp`; `Table::scattering`; then the printed operating-point variables through `Table::with_operating_point_variables`; a `print` entry that is no operating-point variable is `E0801`. The default probes of a run do not apply to `sp`.

**Where**: `crates/piperine-api/src/session/scattering.rs`
**Also touches**: `crates/piperine-api/tests/analyses/scattering.rs`
**Depends on**: T12
**Requirement**: HAN-01, HAN-02, HAN-04
**Lane**: api-sp
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C1 (HAN-01 AC 1): `scattering::an_sp_run_gives_a_frequency_and_a_magnitude_and_phase_per_entry`: the twin `sp_lpf`, `ports = [in, out]`, `from 1e3`, `to 1e9`, `per_decade 1`: 9 columns, 7 rows, `freq` 1e3 to 1e9
- [ ] C6 (HAN-01 AC 6): `scattering::an_operating_point_variable_prints_after_the_matrix`
- [ ] C7 (HAN-01 AC 7): `scattering::a_print_entry_that_is_no_operating_point_variable_is_e0801`: `print = [out]`
- [ ] C8 (HAN-01 AC 8): `scattering::a_port_ties_its_node_to_ground_through_z0_at_the_operating_point`: a module that drives 1 mA into `a` and lists `let level = v(a);`, 1 nF from `a` to `gnd`, `ports = [a]`, `z0 = 50`, `print = [<instance>.level]`: every row holds 0.05 under `ToleranceContract::DC_VOLTAGE`
- [ ] C10 (HAN-02 AC 10): `scattering::a_port_that_names_nothing_is_e0801`
- [ ] C11 (HAN-02 AC 11): `scattering::a_port_that_is_not_one_analog_node_is_p0010`: `v(in, out)`, `i(r1)`, a discrete net, `r1.r`, `gnd`; each message holds the entry and `a port is a node to`
- [ ] C12 (HAN-02 AC 12): `scattering::two_ports_on_one_node_are_p0010`: `[in, in]`, and a child's port with the signal bound to it; the message holds both entries
- [ ] C17 (HAN-04 AC 17): `scattering::sp_lpf_agrees_with_its_closed_form`: at 1e3, 1e6, 1e7, 1e9 Hz the 24 magnitudes and 24 phases of `design.md` "Oracles", magnitudes under `ToleranceContract::AC_MAGNITUDE`, phases (converted to radians) under `AC_PHASE`
- [ ] `scattering::a_z0_per_port_sets_each_port_reference`: `z0 = [50, 75]` at 1 Hz: `|S11| = 0.5555555555555556`, `|S22| = 0.3333333333333333`, `|S21| = |S12| = 0.5443310539518174` under `AC_MAGNITUDE`

**Tests**: nine integration tests in `tests/analyses/scattering.rs` over MSL source, with the values above. The twin source is read from `tests/e2e/twins/sp_lpf.msl` (T25); a test that needs another design writes its text inline as `analyses.rs` does
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(api): the sp analysis of a run`

---


#### T14: `Fourier::of`

**What**: The computation of `design.md` "Fourier", steps 1 to 5, replacing T5's scaffold.

**Where**: `crates/piperine-api/src/fourier.rs`
**Also touches**: `crates/piperine-api/tests/analyses/fourier.rs`
**Depends on**: T6
**Requirement**: HAN-05, HAN-06, HAN-08
**Lane**: api-fourier
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C21 (HAN-05 AC 2): `fourier::three_tones_on_the_grid_give_their_magnitudes_and_phases` (first row of the synthesized tables of `design.md`: magnitudes 0.5, 1, 0.3, 0.1; phases 0, 30, 90; rows 4 to 9 under 1e-12; `thd` 31.622776601683793), each through `ToleranceContract::FUNCTION_GRID`; and `fourier::uneven_samples_are_interpolated_onto_the_grid` (fourth row) under `AC_MAGNITUDE`
- [ ] C33 (HAN-06 AC 14): `fourier::a_signal_that_is_no_column_is_e0801`
- [ ] C34 (HAN-06 AC 15): `fourier::a_column_that_is_not_real_or_a_short_table_is_p0010`: a column of a discrete carrier; a table of 0.9 periods, the message holding the span and the period
- [ ] C38 (HAN-08 AC 1): `fourier::hd2_and_hd3_are_the_second_and_third_harmonics_in_percent`: `hd2 = 30`, `hd3 = 10` on the first table
- [ ] C39 (HAN-08 AC 2): `fourier::hd3_and_hd2_are_nan_when_their_rows_do_not_exist`: `harmonics = 2` gives `hd3` NaN and `hd2 = 30`; `harmonics = 1` gives both NaN and `thd = 0`
- [ ] C40 (HAN-08 AC 3): `fourier::intermodulation_products_fall_on_their_rows` (second row of the synthesized tables)
- [ ] C41 (HAN-08 AC 4): `fourier::a_constant_signal_has_no_fundamental`: row 0 is 2.5; `thd`, `hd2`, `hd3` and the normalized values of rows 1 to 9 are NaN
- [ ] `fourier::a_table_longer_than_a_period_uses_its_last_period`: three periods whose first two hold another amplitude give the last period's values

**Tests**: eight integration tests in `tests/analyses/fourier.rs` over tables the test builds, with the exact values of `design.md`
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(api): the Fourier table of a signal`

---


#### T15: A Fourier table as rows

**What**: `Table::fourier(table)`: the columns `harmonic`, `freq`, `mag`, `phase`, `norm_mag`, `norm_phase`, one row per harmonic; `Table::distortion(table)`: `[("thd", ..), ("hd2", ..), ("hd3", ..)]`.

**Where**: `crates/piperine-api/src/table/harmonics.rs`
**Also touches**: nothing else
**Depends on**: T6
**Requirement**: HAN-05
**Lane**: api-fourier
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `table::harmonics::tests::a_fourier_table_has_a_row_per_harmonic_and_three_measures`: a `FourierTable` of rows 0 to 2 gives 3 rows of 6 cells in the order above, and the three pairs in the order `thd`, `hd2`, `hd3`

**Tests**: one inline unit test
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(api): a Fourier table as rows`

---


#### T16: The Fourier window of a transient

**What**: `FourierWindow` (design, "Fourier"): a step observer over the columns of the printed analog signals that keeps the steps of the last `1/f` and the one before; `Probe::is_analog_signal`; `TransientRunner` runs it beside the recorder when `spec.fourier` is set and, at the end, calls `Fourier::of` per signal into `session.outcome.fourier`; a window that spans less than a period fails `P0010` naming `fourier` and the end time.

**Where**: `crates/piperine-api/src/session/fourier_window.rs`
**Also touches**: `crates/piperine-api/src/session/transient.rs`, `src/probe.rs` (`is_analog_signal`), `src/recorder.rs` (the fan-out of two observers, if `Tap` is where it lives), `crates/piperine-api/tests/analyses/fourier_runs.rs`
**Depends on**: T6
**Requirement**: HAN-05, HAN-06
**Lane**: api-records
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C20 (HAN-05 AC 1): `fourier_runs::a_transient_with_fourier_gives_a_table_per_printed_analog_signal`: a 1 V, 1 kHz sine source into two 1 kohm resistors in series, `print = [vin, out]`, `stop 3e-3`, `max_step 1e-6`, `fourier 1e3`: two tables in that order, 10 rows each; row 1 of `out` has magnitude 0.5 and of `vin` 1.0 under `AC_MAGNITUDE`; `thd` of each is under 0.1
- [ ] C22 (HAN-05 AC 3): `fourier_runs::print_step_from_and_a_table_file_do_not_change_a_harmonic`: the same run with `print_step 1e-4`, with `from 1e-3`, and with a table file gives `FourierTable`s equal to the first run's, field for field; and the inline `session::fourier_window::tests::the_window_keeps_one_period_of_steps`: 10 000 steps of 1e-6 at `f = 1e3` leave at most 1002 rows
- [ ] C25 (HAN-05 AC 6): `fourier_runs::a_discrete_carrier_and_a_param_get_no_table`: a run printing a node, a `bit` net and `r1.r` gives one table
- [ ] C26 (HAN-05 AC 7): `fourier_runs::the_library_function_and_the_run_key_give_the_same_table`: `Fourier::of` on the table of the same run without `fourier` (no print grid) equals the outcome's table, field for field
- [ ] C35 (HAN-06 AC 16): `fourier_runs::a_finish_inside_the_first_period_is_p0010`: a model that calls `finish` at 2e-4 in a run of `stop 3e-3`, `fourier 1e3`
- [ ] C69 (edge): `fourier_runs::a_run_that_prints_no_analog_signal_gives_no_table`

**Tests**: six integration tests in `tests/analyses/fourier_runs.rs` and one inline unit test, with the values above
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(api): a transient gives the Fourier tables of its last period`

---


#### T17: The Fourier tables of a `pss` orbit

**What**: `PeriodicRunner`: when `spec.fourier` is set, `Fourier::of` runs on the table of the raw orbit, per analog signal, before the table is resampled.

**Where**: `crates/piperine-api/src/session/periodic.rs`
**Also touches**: `crates/piperine-api/tests/analyses/fourier_runs.rs`
**Depends on**: T16
**Requirement**: HAN-05, HAN-08
**Lane**: api-records
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C23 (HAN-05 AC 4): `fourier_runs::a_pss_run_transforms_its_orbit`: `pss_rc`, `period 4e-6`, `tstab 8e-6`, `max_step 1e-9`, `fourier 250e3`, `print = [vout]`: one table of 10 rows whose row 0 is 0.5 under `AC_MAGNITUDE`
- [ ] C43 (HAN-08 AC 6): `fourier_runs::the_pss_rc_orbit_has_the_harmonics_of_its_analytic_orbit`: rows 1, 3, 5 = 0.3419115728818938, 0.044083342010661386, 0.016114668102945873 under `AC_MAGNITUDE`; `hd3 = 12.893199735561177` under `AC_MAGNITUDE`

**Tests**: two integration tests with the values above
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(api): a pss run gives the Fourier tables of its orbit`

---


#### T18: A flow term in a transient and in a `pss`

**What**: `Probe::column_with` gives `Column::Term` for a `Probe::Term`; the recorder reads `StepView::term_value` and interpolates it on a print grid as an unknown; `can_stream` holds for it. `PeriodicRunner` sets `record_terms`; `Table::transient_with` reads `TransientStep::term_value` in place of its `E0801`. `FourierWindow` takes a term as an analog signal.

**Where**: `crates/piperine-api/src/recorder.rs`
**Also touches**: `crates/piperine-api/src/probe.rs`, `src/table.rs`, `src/session/periodic.rs`, `crates/piperine-api/tests/analyses/flow_terms.rs`
**Depends on**: T17
**Requirement**: HAN-14
**Lane**: api-records
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C60 (HAN-14 AC 1): `flow_terms::a_transient_prints_i_of_an_instance_on_its_grid`: `tran_rc`, `stop 5e-6`, `print_step 1e-7`, `print = [vin, out, i(r1)]`: 51 rows, 4 columns, the last named `i(r1)`
- [ ] C61 (HAN-14 AC 2): `flow_terms::a_pss_prints_i_of_an_instance_over_the_orbit`: `pss_rc` printing `vin`, `vout`, `i(r1)`: every row holds `(vin - vout) / 1000` under `ToleranceContract::FUNCTION_GRID`
- [ ] C65 (HAN-14 AC 6, transient half): `flow_terms::i_of_a_resistor_is_its_voltage_over_its_resistance_in_a_transient`: every row of the first run holds `(vin - out) / 1000` under `FUNCTION_GRID`
- [ ] the existing test that pinned the `E0801` of a flow term in a transient is replaced by these, and its replacement is named in the commit

**Tests**: three integration tests in `tests/analyses/flow_terms.rs` with the values above
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(api): a transient and a pss print the flow of any branch`

---


#### T19: A flow term in `ac` and in `sens`

**What**: `FrequencyRunner::ac` gives the solver the printed terms (`with_terms`) and `Table::frequency` writes `mag(i(<instance>))` and `phase(i(<instance>))` from `term_phasor` in place of its `E0801`; `SensitivityRunner` gives the terms (`with_terms`) and `Table::sensitivities` reads them by label. `noise`, `tf`, `pz` keep their refusals.

**Where**: `crates/piperine-api/src/table.rs`
**Also touches**: `crates/piperine-api/src/session/{frequency,sensitivity}.rs`, `crates/piperine-api/tests/analyses/flow_terms.rs`
**Depends on**: T18
**Requirement**: HAN-14
**Lane**: api-records
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C62 (HAN-14 AC 3): `flow_terms::an_ac_run_prints_the_magnitude_and_phase_of_i`: `ac_rc`, `from 1e3`, `to 1e7`, `per_decade 1`, `print = [i(r1)]`: the columns `freq`, `mag(i(r1))`, `phase(i(r1))`; at 1e5 Hz `7.0710678118654752e-4` under `AC_MAGNITUDE` and 45 degrees under `AC_PHASE`
- [ ] C63 (HAN-14 AC 4): `flow_terms::a_sens_run_prints_the_sensitivity_of_i`: a row per param of `wrt` for `i(r2)`
- [ ] C64 (HAN-14 AC 5): `flow_terms::the_divider_current_has_its_closed_form_sensitivities`: `-6.25e-7`, `-6.25e-7`, `2.5e-4` under `ToleranceContract::SENSITIVITY`
- [ ] C66 (HAN-14 AC 6, ac half): `flow_terms::i_of_a_resistor_is_its_voltage_over_its_resistance_in_ac`: printing `vin`, `out`, `i(r1)`: at each row the phasor of `i(r1)` equals `(vin - out) / 1000` under `FUNCTION_GRID` in real and imaginary part
- [ ] C70 (edge): `flow_terms::noise_tf_and_pz_keep_their_refusal_of_a_flow_term`

**Tests**: five integration tests with the values above
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(api): ac and sens print the flow of any branch`

---


#### T20: The metadata lists the operating-point variables

**What**: `Metadata::of` fills `operating_point_variables` (design, "The metadata"): per instance in the order params are listed, the body's host-listed observables in body order, each with the host path of T731 and its type as written.

**Where**: `crates/piperine-api/src/metadata.rs`
**Also touches**: `crates/piperine-api/tests/session/metadata.rs`
**Depends on**: T6
**Requirement**: HAN-10
**Lane**: api-metadata
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C44 (HAN-10 AC 1): `metadata::operating_point_variables_are_listed_in_instance_order_with_their_types`: a top with `g1`, `g2` of a module `G` whose `analog` block has `let id = ..;` (`f64`) and whose body has `let on: bool = ..;` gives `[Top.g1.on bool, Top.g1.id f64, Top.g2.on bool, Top.g2.id f64]` (body order as the `Ir` lists it; the test pins the order it asserts against `Body::observables`)
- [ ] C45 (HAN-10 AC 2): `metadata::a_shadowing_analog_let_is_listed_under_analog`: a module with a param `gm` and `let gm = ..;` in its `analog` block lists `Top.g.analog.gm`
- [ ] C47 (HAN-10 AC 4): `metadata::every_listed_operating_point_variable_prints`: for the two designs above and a design holding one `std::spice` diode, an `op` run with `print` = every listed path completes and has one column per path
- [ ] C48 (HAN-10 AC 5): `metadata::a_design_without_variables_lists_none`: `tran_rc`

**Tests**: four integration tests in `tests/session/metadata.rs` with the lists above
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(api): the metadata lists the operating-point variables`

---


#### T21: `piperine run` prints `sp` and the Fourier blocks

**What**: `sp` in the list of analyses of the lone-file message; after the table or the `wrote` line, per `FourierTable` of the outcome: a blank line, `fourier <signal>`, the table of `Table::fourier`, the summary of `Table::distortion` (design, "The command line").

**Where**: `crates/piperine-cli/src/commands/run.rs`
**Also touches**: `crates/piperine-cli/src/render/` (only if `write_summary` needs a header form), `crates/piperine-cli/tests/commands/analyses.rs`
**Depends on**: T6
**Requirement**: HAN-03, HAN-05, HAN-08
**Lane**: cli
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C16 (HAN-03 AC 16): `analyses::sp_prints_its_header_and_table_and_writes_the_csv`: `sp_lpf` with `--analysis sp --ports in,out --from 1e3 --to 1e9 --per-decade 1`: exit 0, first line `run sp_lpf: sp, top SpLpf`, a header row of 9 names, 7 rows; with `--csv` the file has 8 lines and the same header
- [ ] C27 (HAN-05 AC 8): `analyses::a_fourier_run_prints_a_block_per_signal_after_the_table`: the divider of T16 printed with `--fourier 1e3`: after the table, `fourier Top.vin` then `fourier Top.out` (the labels the table's columns have), each followed by a header `harmonic freq mag phase norm_mag norm_phase`, 10 rows and the lines `thd`, `hd2`, `hd3`; and `analyses::a_fourier_run_with_csv_prints_its_blocks_after_the_wrote_line`, whose CSV holds no `fourier` line
- [ ] `analyses::disto_is_refused_on_the_command_line`: exit 1, the diagnostic holds `P0010`, `disto` and `fourier`

**Tests**: four child-process tests in `tests/commands/analyses.rs`
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(cli): piperine run prints sp and the Fourier tables`

---


#### T22: `piperine info` prints `opvars`

**What**: A fifth table `opvars` (columns `path`, `type`) after `aliases`, from `Metadata::operating_point_variables`.

**Where**: `crates/piperine-cli/src/commands/info.rs`
**Also touches**: `crates/piperine-cli/tests/commands/info.rs`
**Depends on**: T6
**Requirement**: HAN-10
**Lane**: cli
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C46 (HAN-10 AC 3): `info::info_prints_the_opvars_table_after_aliases`: the `G` design of T20 prints the heading `opvars`, the header `path type` and the row `Top.g1.id f64` after the `aliases` table
- [ ] C49 (HAN-10 AC 5): `info::info_prints_an_empty_opvars_table`: `tran_rc` prints the heading `opvars` and its header and no row
- [ ] the existing `info_prints_params_ports_and_streams` keeps its assertions

**Tests**: two child-process tests in `tests/commands/info.rs`
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(cli): piperine info lists the operating-point variables`

---


#### T23: Python: `sp`, the Fourier tables and `Fourier.of`

**What**: `FourierTable` and `Harmonic` as frozen dataclasses; `Outcome.fourier`, a mapping from signal to `FourierTable` in print order; `piperine.Fourier.of(table, signal, fundamental, harmonics=9)` over the Rust function; `z0` takes a number or a sequence; a NaN stays a `float('nan')`.

**Where**: `crates/piperine-python/src/analyses.rs`
**Also touches**: `crates/piperine-python/src/{session,table,lib}.rs`, `python/piperine/{__init__.py,session.py,table.py,_piperine.pyi}` and a new `python/piperine/fourier.py`, `crates/piperine-python/tests/test_host_analyses.py`
**Depends on**: T6
**Requirement**: HAN-15
**Lane**: python
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C50 (HAN-15 AC 1): `test_an_sp_session_returns_the_s_matrix`: `Session(twins, "sp_lpf.msl", analysis="sp", ports=["in", "out"], z0=50, from_=1e3, to=1e9, per_decade=1).run()` has the 9 columns and, at 1e6 Hz, `mag(S21) == pytest.approx(0.486673261223782, rel=1e-3)`; `z0=[50, 75]` is accepted
- [ ] C51 (HAN-15 AC 2): `test_a_fourier_session_gives_a_table_per_signal_in_its_outcome`: `pss_rc` with `fourier=250e3`: `session.outcome.fourier[<label of vout>].hd3 == pytest.approx(12.893199735561177, rel=1e-3)`, 10 harmonics
- [ ] C52 (HAN-15 AC 3): `test_fourier_of_a_table_is_the_run_keys_table`: `piperine.Fourier.of(table, signal, 250e3)` of the same run's raw table equals the outcome's table

**Tests**: three pytest tests in `test_host_analyses.py`; `rel=1e-3` is `ToleranceContract::AC_MAGNITUDE`'s bound, named in a comment that cites it
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(python): sp, the Fourier tables and Fourier.of`

---


#### T24: Python: the listed variables and the surface rows

**What**: `OperatingPointVariableInfo` and `Metadata.operating_point_variables`; the rows of `host_surface.tsv` for every item this feature adds (`RequestAnalysis::Sp`, `FourierRequest` and its fields and constants, `RunSpec.fourier`, `RequestOverrides.{ports,z0,fourier,harmonics}`, `Fourier`, `Fourier::of`, `Fourier::GRID`, `Fourier::ROUNDING_FLOOR`, `FourierTable` and `Harmonic` and their fields, `RunOutcome.fourier`, `RunOutcome::fourier_of`, `OperatingPointVariableInfo` and its fields, `Metadata.operating_point_variables`, `Table::scattering`, `Table::fourier`, `Table::distortion`), each bound or an exception with its reason; the rows of `api_cases.tsv` for each bound operation.

**Where**: `crates/piperine-python/tests/host_surface.tsv`
**Also touches**: `crates/piperine-python/tests/api_cases.tsv`, `crates/piperine-python/src/metadata.rs`, `python/piperine/metadata.py`, `tests/test_host_analyses.py`
**Depends on**: T23
**Requirement**: HAN-15
**Lane**: python
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C53 (HAN-15 AC 4): `test_the_outcome_holds_noise_fourier_and_statistics` and `test_metadata_lists_the_operating_point_variables` (the `G` design of T20 gives the four paths and types)
- [ ] C54 (HAN-15 AC 5): `test_the_checked_in_table_covers_the_installed_host_surface` and `test_every_bound_operation_has_a_matrix_row_and_a_real_test` pass in T32
- [ ] `test_every_rust_request_key_is_a_python_keyword_or_a_reviewed_exception` passes with the four keys as keywords

**Tests**: two pytest tests in `test_host_analyses.py`; the three gates of the surface, the matrix and the request keys
**Gate**: lane: no cargo; built and run in T31

**Commit**: `feat(python): the listed variables and the host surface rows`

---


#### T25: The twin `sp_lpf`

**What**: `sp_lpf.cir` (the deck of `design.md` "Oracles": two port sources, 100 ohm, 1 nF, `sp dec 1 1e3 1e9`, `wrdata sp_lpf_sp S_1_1 S_1_2 S_2_1 S_2_2`), `sp_lpf.msl` (module `SpLpf` with signals `in`, `out`, `Resistor { r: 100.0 }(in, out)`, `Capacitor { c: 1n }(out, gnd)`, no source: the ports are the run's), `sp_lpf.command` (`piperine run sp_lpf.msl --analysis sp --ports in,out --z0 50 --from 1e3 --to 1e9 --per-decade 1`). The `.stdout` is pinned from the built binary in T33.

**Where**: `tests/e2e/twins/sp_lpf.cir`
**Also touches**: `tests/e2e/twins/sp_lpf.msl`, `tests/e2e/twins/sp_lpf.command`
**Depends on**: T6
**Requirement**: HAN-04
**Lane**: parity
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the three files exist, the `.msl` opens with the `//!` header the twins carry and uses `mod devices; use devices::*;` as `tran_rc.msl` does
- [ ] the deck was run once with the installed ngspice by the lane (ngspice is not cargo) and printed seven rows

**Tests**: the fixture is exercised by T13 (closed form), T26 (ngspice) and T33 (bytes); the lane's own check is one `ngspice -b` run of the deck
**Gate**: lane: no cargo; built and run in T31

**Commit**: `test(parity): the twin sp_lpf`

---


#### T26: `sp_lpf` against ngspice

**What**: A module `sp` of the target `parity`: the S-matrix of the twin through `Bench` and `CircuitInstance::sp` on ngspice's grid against the four vectors of the golden.

**Where**: `crates/piperine-parity/tests/parity/sp.rs`
**Also touches**: nothing else (a reader of the golden's four complex vectors, if `golden.complex` reads one vector per file, is a method of the comparison type in this file)
**Depends on**: T25
**Requirement**: HAN-04
**Lane**: parity
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C18 (HAN-04 AC 18): `sp::sp_lpf` passes: 7 rows; each of the four entries under `ToleranceContract::AC_MAGNITUDE`, and under `AC_PHASE` where `ToleranceContract::phase_applies`
- [ ] C19 (HAN-04 AC 19): `sp::sp_lpf_runs_and_prints_the_skip_line_without_ngspice` passes: with the lookup that skips, the sweep still solves and the skip line of `Ngspice::skip_line("sp_lpf")` is printed (the form of `tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice`)

**Tests**: two parity tests in `tests/parity/sp.rs`
**Gate**: lane: no cargo; built and run in T31

**Commit**: `test(parity): the S-matrix of sp_lpf against ngspice`

---


#### T27: `Fourier::of` on ngspice's own samples

**What**: `four_grid.cir`: a 1 kHz, 1 V sine through 1 kohm into a diode to ground (`IS=1e-14 N=1`), `tran 5u 3m`, `wrdata four_grid_tran v(out)` of the solved points (no `.options interp`), then `fourier 1k v(out)`. A module `fourier` of the target `parity`: build a `piperine::Table` (`time`, `out`) from the golden's samples, call `Fourier::of` with `fundamental 1e3`, and compare each of the 10 rows with ngspice's printed table (`HarmonicTable::printed`): magnitude under `AC_MAGNITUDE`, phase (degrees to radians, both wrapped) under `AC_PHASE` where `phase_applies(magnitude)`, THD under `AC_MAGNITUDE`. `HarmonicTable::printed` gains the phase and the THD if it reads only magnitudes today.

**Where**: `crates/piperine-parity/tests/parity/fourier.rs`
**Also touches**: `tests/e2e/twins/four_grid.cir`, `crates/piperine-parity/src/spice/harmonics.rs`
**Depends on**: T6
**Requirement**: HAN-07
**Lane**: parity
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C36 (HAN-07 AC 17): `fourier::four_grid_agrees_with_ngspice_on_ngspice_samples` passes on all 10 rows and the THD
- [ ] the deck was run once with the installed ngspice by the lane and printed a table of 10 harmonics

**Tests**: one parity test; no twin `.msl` is needed, the samples are ngspice's
**Gate**: lane: no cargo; built and run in T31

**Commit**: `test(parity): the Fourier table on ngspice's own samples`

---


#### T28: `four_diode` end to end against ngspice

**What**: A second test of the module `fourier`: the twin `four_diode.msl` (of `spec-closure` T423; if `baseline.md` says it is missing, this task writes it from `four_diode.cir` and says so in its commit) run through `Session` with `analysis = transient`, `stop 3e-6`, `max_step 2e-9`, `fourier 1e6`, `print` of its output; harmonics 1 to 5 and the THD of the outcome's table against the `.four` table ngspice prints for `four_diode.cir`. The twin's `.command` and `.stdout` are not edited. If a harmonic misses the bound, the task stops and reports the measured deviations (Question B); no bound is changed.

**Where**: `crates/piperine-parity/tests/parity/fourier.rs`
**Also touches**: `tests/e2e/twins/four_diode.msl` only when missing
**Depends on**: T27
**Requirement**: HAN-07
**Lane**: parity
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C37 (HAN-07 AC 18): `fourier::four_diode_agrees_with_ngspice_on_five_harmonics_and_thd` passes under `ToleranceContract::AC_MAGNITUDE`

**Tests**: one parity test
**Gate**: lane: no cargo; built and run in T31

**Commit**: `test(parity): the Fourier table of four_diode against ngspice`

---


#### T29: The specification lists the keys

**What**: Where `baseline.md` section (3) found run keys listed (`docs/spec/appendix_c_implementation.md` at least): the rows `ports`, `z0`, `fourier`, `harmonics` with their defaults and the analyses that read them; `sp` among the host's analyses; §16.3's row for S-parameters and for distortion name the keys. No rule of the language changes.

**Where**: `docs/spec/appendix_c_implementation.md`
**Also touches**: `docs/spec/part_v_execution.md` (the two rows of §16.3), any other list `baseline.md` names
**Depends on**: T6
**Requirement**: HAN-12
**Lane**: docs
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C55 (HAN-12 AC 3): the four keys and `sp` are in the appendix
- [ ] the documentation and spec-structure guards stay green in T31

**Tests**: the guards `cargo test -p piperine-repository-guards --test documentation` and `cargo test -p piperine-language --test spec_structure`, run in T31
**Gate**: lane: no cargo; built and run in T31

**Commit**: `docs(spec): the run keys of sp and fourier`

---


#### T30: `GAPS.md` and `ROADMAP.md`

**What**: `GAPS.md`: H2 no longer lists S-parameters, Fourier and distortion (what is left of the row, if anything, keeps its owner); the H14 row leaves; H4 loses its clause on H14 and names the `opvars` table as delivered; the sentence of §7 that counts four analyses names the ten; §4.9 states beside `portnum` that a port of an `sp` run terminates its node at the operating point; U1's list loses `disto_diode` only if a twin now covers it (it does not: the row stays and says why, Q2 (b)). `ROADMAP.md`: item 9 delivered.

**Where**: `GAPS.md`
**Also touches**: `ROADMAP.md`
**Depends on**: T6
**Requirement**: HAN-12
**Lane**: docs
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C67 (HAN-12 AC 4): no `| H14 |` row; the H2 row holds none of `S-parameters`, `Fourier`, `distortion`
- [ ] the worklist and documentation guards stay green in T31

**Tests**: the guards of `piperine-repository-guards` (`documentation`, `worklists`), run in T31
**Gate**: lane: no cargo; built and run in T31

**Commit**: `docs(gaps): the host analyses are delivered`

---


### Phase 3: Merge and build (one lane)


#### T31: Merge the lanes and build

**What**: Merge the nine lane branches into `feature/host-analyses` in the order of the Execution Plan (plain merges, no squash, no force). Run the Build line, then `Run api`, `Run analyses`, `Run session`, `Run solver`, `Run cli`, `Run parity`, the documentation and worklist guards, each once. Each failure goes back to the lane's owner as a fix round (Sonnet; Opus after three failed verifications); a rerun reruns only the failed target. `git grep -n 'host-analyses T1[34]'` must be empty: a scaffold refusal left is a failure of its lane. Remove the lane worktrees after their branches are pushed.

**Where**: `.specs/features/host-analyses/tasks.md`
**Also touches**: the fix commits, each in the files of the lane that owns the failure
**Depends on**: T11, T13, T14, T15, T19, T20, T21, T22, T24, T26, T28, T29, T30
**Requirement**: HAN-01 to HAN-08, HAN-10, HAN-14
**Lane**: merge
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the Build line is green with zero warnings
- [ ] the six runs and the guards are green
- [ ] no scaffold refusal is left
- [ ] the tasks T7 to T30 are marked done here with their commit hashes

**Tests**: every `Run` line named in What, once
**Gate**: phase

**Commit**: `docs(specs): host-analyses lanes merged and built`

---


#### T32: The wheel and the Python suite

**What**: `Run py` once on the merged head. Failures go to the python lane's owner.

**Where**: `.specs/features/host-analyses/proofs-python.log`
**Also touches**: fix commits in the python lane's files
**Depends on**: T31
**Requirement**: HAN-15
**Lane**: merge
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `Run py` is green; its output is kept as the log

**Tests**: `Run py`
**Gate**: phase

**Commit**: `test(python): the host analyses pass on the installed wheel`

---


#### T33: The bytes of the twins

**What**: Pin `tests/e2e/twins/sp_lpf.stdout` from the built binary's output of `sp_lpf.command`, after checking by eye and by T13's closed-form test that the 1e6 Hz row holds `mag(S21)` 0.486673 and `phase(S21)` -13.2582; add `sp_lpf` to the twins `twins.rs` runs (a test `the_sp_twin_runs` if the file lists twins by name); confirm every other `.stdout` has the `sha256sum` of `baseline.md` section (7).

**Where**: `tests/e2e/twins/sp_lpf.stdout`
**Also touches**: `crates/piperine-cli/tests/twins.rs`
**Depends on**: T31
**Requirement**: HAN-03, HAN-04
**Lane**: merge
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C71 (success criterion): `every_twin_prints_the_bytes_it_printed_before_the_move` passes and no existing `.stdout` changed (`git diff --stat main -- tests/e2e/twins/*.stdout` lists only `sp_lpf.stdout`)
- [ ] `the_sp_twin_runs` passes

**Tests**: `Run twins`
**Gate**: phase

**Commit**: `test(cli): the twin sp_lpf prints its S-matrix`

---


### Phase 4: The Book (one lane, after the build)


#### T34: The Book: the command line

**What**: In "The command line": one `sp` run (the `sp_lpf` command and its table), one `fourier` run (the `pss_rc` command with `--fourier 250e3` and its block), the `opvars` table of `piperine info`, and one sentence that distortion is read from the Fourier table (`hd2`, `hd3`, `thd`), spread where the chapter already shows runs and `info`, not as a new reference section. Each listing: a test in `tests/book/cli.rs` that runs the binary and compares the printed text, and a row of `tests/book/inventory.tsv`; each sentence that states a value: a row of the claims.

**Where**: `docs/book/content.html`
**Also touches**: `tests/book/cli.rs`, `tests/book/inventory.tsv`, the claims table
**Depends on**: T33
**Requirement**: HAN-12
**Lane**: book
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C72 (HAN-12 AC 1): `cli::the_sp_run_of_the_chapter_prints_its_s_matrix`, `cli::the_fourier_run_of_the_chapter_prints_its_harmonics` and `cli::info_of_the_chapter_lists_its_operating_point_variables` pass (run book)
- [ ] `inventory_guard` and `claims_guard` pass

**Tests**: three Book tests and the two guards
**Gate**: phase (`Run book`)

**Commit**: `docs(book): sp, fourier and opvars on the command line`

---


#### T35: The Book: the host library

**What**: In "The host library": `session.outcome()` read in Rust (a listing under `tests/book/listings/`, compiled) and `session.outcome` in Python, with `outcome.fourier`; every place the chapter read `noise_report()`, `statistics()` or `run_timing()` reads the outcome. Each listing has its test in `tests/book/host.rs` (and the Python one in `crates/piperine-python/tests/test_book.py`) and its inventory row.

**Where**: `tests/book/host.rs`
**Also touches**: `docs/book/content.html` (the host chapter only; T34 owns the command-line chapter, and the two tasks are done by one lane in order), `tests/book/listings/`, `tests/book/inventory.tsv`, `crates/piperine-python/tests/test_book.py`
**Depends on**: T32
**Requirement**: HAN-12
**Lane**: book
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] C73 (HAN-12 AC 2): `host::the_outcome_of_the_chapter_holds_its_fourier_tables` passes (run book)
- [ ] `listing_guard` passes; `test_book.py` passes in a rerun of `Run py` restricted to that file

**Tests**: one Book test, the listing guard, the Python Book test
**Gate**: phase (`Run book`)

**Commit**: `docs(book): the outcome of a run in the host chapter`

---


#### T36: The Book is built, published and reviewed

**What**: `python3 docs/book/build.py`; republish the Book and Spec artifacts (the slugs of the project's memory); `Run book` once more on the built text; then stop for the user's review of the Book. The feature does not merge before the user has read the changed sections.

**Where**: `docs/book/index.html`
**Also touches**: the built outputs `build.py` writes
**Depends on**: T34, T35
**Requirement**: HAN-12
**Lane**: book
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `Run book` is green
- [ ] the two artifacts are republished and their links are in `## Handoff`
- [ ] the user's words on the Book are quoted in `## Handoff`

**Tests**: `Run book`
**Gate**: phase

**Commit**: `docs(book): rebuild with the host analyses`

---


### Phase 5: Verification and close


#### T37: Verification (Opus)

**What**: `check_proofs.py host-analyses`, then fresh Opus verifiers, none of them an author: one per story of the spec (S-parameters; Fourier and distortion; metadata and outcome; flow terms; Python and documents). Each judges whether a check's test would fail if its claim were false, tries inputs nobody named (a 1-port and a 3-port `sp`; `harmonics = 99`; a `fourier` not a divisor of the run; a term of an instance two levels down), compares every tolerance used with `ToleranceContract`, and looks for a silent value (a 0, an empty list, a NaN nobody specified). Regressions are judged against `main`. Findings are fixed in one pass and written with their commits in `verification.md`.

**Where**: `.specs/features/host-analyses/verification.md`
**Also touches**: `proofs.md`, the fix commits
**Depends on**: T36
**Requirement**: every requirement
**Lane**: close
**Executor**: Opus

**Done when**:
- [ ] `verification.md` has a row per check and every finding closed by a commit
- [ ] `check_proofs.py` is green at the head after the fixes

**Tests**: every proof of `## Checks` through `check_proofs.py`
**Gate**: phase

**Commit**: `docs(specs): verify host-analyses`

---


#### T38: The full gate, once, and the close

**What**: The full gate of "Gate Check Commands", each stage once (a rerun only of what failed, after its fix). `validate_verification.py host-analyses`. Then, with the user's go-ahead for the merge and the push: merge to `main`, push, remove the worktree, and add the decision row to `.specs/STATE.md` (the next MD number) recording Q1 to Q3, Questions A and B as answered, and the removal of the four getters.

**Where**: `.specs/STATE.md`
**Also touches**: `proofs.md`, `tasks.md` (`## Handoff`)
**Depends on**: T37
**Requirement**: every requirement
**Lane**: close
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the three stages of the gate are green
- [ ] `validate_verification.py` exits 0
- [ ] `main` holds the merge and the worktree is removed

**Tests**: `cargo test --workspace` once, the buck stage, `Run py`
**Gate**: full

**Commit**: `docs(specs): close host-analyses`

---


## Checks

One claim per criterion of the spec. A proof `run <name>` reads one line of the output of the `Run <name>` line of the header; a proof in backticks is a command that exits 0.


**C1** - An `sp` run gives `freq` and a magnitude and a phase per entry of the matrix, row-major, one row per frequency. (HAN-01, AC 1)
Proof: run analyses | test scattering::an_sp_run_gives_a_frequency_and_a_magnitude_and_phase_per_entry ... ok

**C2** - One `z0` is used for every port. (HAN-01, AC 2)
Proof: run api | test request::tests::one_z0_is_used_for_every_port ... ok

**C3** - A list of `z0` gives each port its own. (HAN-01, AC 3)
Proof: run api | test request::tests::a_z0_list_gives_each_port_its_own ... ok

**C4** - `z0` not given is 50 for every port. (HAN-01, AC 4)
Proof: run api | test request::tests::z0_not_given_is_50_for_every_port ... ok

**C5** - With more than 9 ports each entry is named `S<i>_<j>`. (HAN-01, AC 5)
Proof: run api | test table::scattering::tests::ten_ports_name_each_entry_with_an_underscore ... ok

**C6** - An operating-point variable printed by an `sp` run is a column after the matrix. (HAN-01, AC 6)
Proof: run analyses | test scattering::an_operating_point_variable_prints_after_the_matrix ... ok

**C7** - Any other `print` entry of an `sp` run is `E0801`. (HAN-01, AC 7)
Proof: run analyses | test scattering::a_print_entry_that_is_no_operating_point_variable_is_e0801 ... ok

**C8** - A port ties its node to `gnd` through its `z0` at the operating point: 1 mA into 50 ohm reads 0.05 V. (HAN-01, AC 8)
Proof: run analyses | test scattering::a_port_ties_its_node_to_ground_through_z0_at_the_operating_point ... ok

**C9** - `sp` without `ports`, or with none, is `P0010` naming the key. (HAN-02, AC 9)
Proof: run api | test request::tests::sp_without_ports_is_p0010 ... ok

**C10** - A port that names nothing is `E0801`. (HAN-02, AC 10)
Proof: run analyses | test scattering::a_port_that_names_nothing_is_e0801 ... ok

**C11** - A port that is not one analog node, or is `gnd`, is `P0010`. (HAN-02, AC 11)
Proof: run analyses | test scattering::a_port_that_is_not_one_analog_node_is_p0010 ... ok

**C12** - Two ports on one node, by one path or two, are `P0010` naming both. (HAN-02, AC 12)
Proof: run analyses | test scattering::two_ports_on_one_node_are_p0010 ... ok

**C13** - A `z0` that is not positive, or a list of the wrong length, is `P0010`. (HAN-02, AC 13)
Proof: run api | test request::tests::a_z0_not_positive_or_of_the_wrong_length_is_p0010 ... ok

**C14** - A key `sp` does not read is `P0010` naming the key and `sp`. (HAN-02, AC 14)
Proof: run api | test request::tests::a_key_sp_does_not_read_is_p0010 ... ok

**C15** - A solve that fails names `sp`, the frequency and the port. (HAN-02, AC 15)
Proof: run solver | test scattering_fault::a_failed_solve_names_the_frequency_and_the_port ... ok

**C16** - The command line prints the header, the table and writes the CSV of an `sp` run. (HAN-03, AC 16)
Proof: run cli | test analyses::sp_prints_its_header_and_table_and_writes_the_csv ... ok

**C17** - `sp_lpf` agrees with its closed form at four frequencies, magnitude and phase of the four entries. (HAN-04, AC 17)
Proof: run analyses | test scattering::sp_lpf_agrees_with_its_closed_form ... ok

**C18** - `sp_lpf` agrees with ngspice's `.sp` under `AC_MAGNITUDE` and `AC_PHASE`. (HAN-04, AC 18)
Proof: run parity | test sp::sp_lpf ... ok

**C19** - With the ngspice comparison disabled the twin still runs and the skip line is printed. (HAN-04, AC 19)
Proof: run parity | test sp::sp_lpf_runs_and_prints_the_skip_line_without_ngspice ... ok

**C20** - A transient with `fourier` gives one table per printed analog signal, in print order, rows 0 to `harmonics`. (HAN-05, AC 1)
Proof: run analyses | test fourier_runs::a_transient_with_fourier_gives_a_table_per_printed_analog_signal ... ok

**C21** - The table is ngspice's computation: the last period, 200 points, linear interpolation, the sums of `CKTfour`. (HAN-05, AC 2)
Proof: run analyses | test fourier::three_tones_on_the_grid_give_their_magnitudes_and_phases ... ok
Proof: run analyses | test fourier::uneven_samples_are_interpolated_onto_the_grid ... ok

**C22** - `print_step`, `from` and a table file do not change a harmonic, and the window holds one period of steps. (HAN-05, AC 3)
Proof: run analyses | test fourier_runs::print_step_from_and_a_table_file_do_not_change_a_harmonic ... ok
Proof: run api | test session::fourier_window::tests::the_window_keeps_one_period_of_steps ... ok

**C23** - A `pss` run with `fourier` transforms its orbit. (HAN-05, AC 4)
Proof: run analyses | test fourier_runs::a_pss_run_transforms_its_orbit ... ok

**C24** - `harmonics` not given is 9. (HAN-05, AC 5)
Proof: run api | test request::tests::harmonics_not_given_is_9 ... ok

**C25** - A discrete carrier and a param get no Fourier table. (HAN-05, AC 6)
Proof: run analyses | test fourier_runs::a_discrete_carrier_and_a_param_get_no_table ... ok

**C26** - `Fourier::of` over a run's table gives the table the run key gives. (HAN-05, AC 7)
Proof: run analyses | test fourier_runs::the_library_function_and_the_run_key_give_the_same_table ... ok

**C27** - The command line prints one `fourier` block per signal after the table, and after the `wrote` line with `--csv`. (HAN-05, AC 8)
Proof: run cli | test analyses::a_fourier_run_prints_a_block_per_signal_after_the_table ... ok
Proof: run cli | test analyses::a_fourier_run_with_csv_prints_its_blocks_after_the_wrote_line ... ok

**C28** - A `fourier` that is not positive, or `harmonics` outside 1 to 99, is `P0010`. (HAN-06, AC 9)
Proof: run api | test request::tests::a_fourier_not_positive_or_harmonics_outside_1_to_99_is_p0010 ... ok

**C29** - `harmonics` without `fourier` is `P0010` naming both. (HAN-06, AC 10)
Proof: run api | test request::tests::harmonics_without_fourier_is_p0010 ... ok

**C30** - A transient that keeps less than one period is `P0010`. (HAN-06, AC 11)
Proof: run api | test request::tests::a_transient_shorter_than_one_period_is_p0010 ... ok

**C31** - A Fourier period longer than the `pss` period is `P0010`. (HAN-06, AC 12)
Proof: run api | test request::tests::a_fourier_period_longer_than_the_pss_period_is_p0010 ... ok

**C32** - `fourier` on an analysis other than `transient` and `pss` is `P0010`. (HAN-06, AC 13)
Proof: run api | test request::tests::fourier_on_another_analysis_is_p0010 ... ok

**C33** - `Fourier::of` of a signal that is no column is `E0801`. (HAN-06, AC 14)
Proof: run analyses | test fourier::a_signal_that_is_no_column_is_e0801 ... ok

**C34** - `Fourier::of` of a column that is not real, or of a table shorter than a period, is `P0010`. (HAN-06, AC 15)
Proof: run analyses | test fourier::a_column_that_is_not_real_or_a_short_table_is_p0010 ... ok

**C35** - A `finish` inside the first period fails the run with `P0010`. (HAN-06, AC 16)
Proof: run analyses | test fourier_runs::a_finish_inside_the_first_period_is_p0010 ... ok

**C36** - `Fourier::of` on ngspice's samples agrees with ngspice's `.four` on every row and the THD. (HAN-07, AC 17)
Proof: run parity | test fourier::four_grid_agrees_with_ngspice_on_ngspice_samples ... ok

**C37** - `four_diode` agrees with ngspice's `.four` on harmonics 1 to 5 and the THD. (HAN-07, AC 18)
Proof: run parity | test fourier::four_diode_agrees_with_ngspice_on_five_harmonics_and_thd ... ok

**C38** - `hd2` and `hd3` are harmonics 2 and 3 over harmonic 1, in percent. (HAN-08, AC 1)
Proof: run analyses | test fourier::hd2_and_hd3_are_the_second_and_third_harmonics_in_percent ... ok

**C39** - `hd3` is NaN under 3 harmonics, and `hd2` under 2. (HAN-08, AC 2)
Proof: run analyses | test fourier::hd3_and_hd2_are_nan_when_their_rows_do_not_exist ... ok

**C40** - Intermodulation products fall on their harmonic rows. (HAN-08, AC 3)
Proof: run analyses | test fourier::intermodulation_products_fall_on_their_rows ... ok

**C41** - A signal with no fundamental has NaN in every normalized value, `thd`, `hd2`, `hd3`. (HAN-08, AC 4)
Proof: run analyses | test fourier::a_constant_signal_has_no_fundamental ... ok

**C42** - `analysis = "disto"` is `P0010` naming `fourier`. (HAN-08, AC 5)
Proof: run api | test request::tests::disto_is_refused_naming_fourier ... ok

**C43** - The `pss_rc` orbit has the harmonics of its analytic orbit. (HAN-08, AC 6)
Proof: run analyses | test fourier_runs::the_pss_rc_orbit_has_the_harmonics_of_its_analytic_orbit ... ok

**C44** - The metadata lists every operating-point variable with its path and type, in order. (HAN-10, AC 1)
Proof: run session | test metadata::operating_point_variables_are_listed_in_instance_order_with_their_types ... ok

**C45** - A shadowing analog `let` is listed under `.analog.`. (HAN-10, AC 2)
Proof: run session | test metadata::a_shadowing_analog_let_is_listed_under_analog ... ok

**C46** - `piperine info` prints the table `opvars` after `aliases`. (HAN-10, AC 3)
Proof: run cli | test info::info_prints_the_opvars_table_after_aliases ... ok

**C47** - Every listed path prints. (HAN-10, AC 4)
Proof: run session | test metadata::every_listed_operating_point_variable_prints ... ok

**C48** - A design without variables lists none. (HAN-10, AC 5)
Proof: run session | test metadata::a_design_without_variables_lists_none ... ok

**C49** - `piperine info` prints an empty `opvars` table for it. (HAN-10, AC 5)
Proof: run cli | test info::info_prints_an_empty_opvars_table ... ok

**C50** - A Python `sp` session returns the table the Rust host gives. (HAN-15, AC 1)
Proof: run py | test_host_analyses.py::test_an_sp_session_returns_the_s_matrix PASSED

**C51** - A Python session with `fourier` gives each signal's table in `outcome.fourier`. (HAN-15, AC 2)
Proof: run py | test_host_analyses.py::test_a_fourier_session_gives_a_table_per_signal_in_its_outcome PASSED

**C52** - `piperine.Fourier.of` gives the run key's table. (HAN-15, AC 3)
Proof: run py | test_host_analyses.py::test_fourier_of_a_table_is_the_run_keys_table PASSED

**C53** - Python gives `session.outcome` and `Metadata.operating_point_variables`. (HAN-15, AC 4)
Proof: run py | test_host_analyses.py::test_metadata_lists_the_operating_point_variables PASSED
Proof: run py | test_host_analyses.py::test_the_outcome_holds_noise_fourier_and_statistics PASSED

**C54** - Every public item is a row of `host_surface.tsv`. (HAN-15, AC 5)
Proof: run py | test_host_surface.py::test_the_checked_in_table_covers_the_installed_host_surface PASSED

**C55** - `docs/spec/` lists the four keys and `sp`. (HAN-12, AC 3)
Proof: `for key in ports z0 fourier harmonics; do grep -q "\`$key\`" docs/spec/appendix_c_implementation.md || exit 1; done; grep -q '\`sp\`' docs/spec/appendix_c_implementation.md`

**C56** - `Session::outcome` gives a `RunOutcome` with its five sections. (HAN-13, AC 1)
Proof: run session | test outcome::a_session_gives_one_outcome_with_its_five_sections ... ok

**C57** - Before a run the outcome holds only the fusion report of the open. (HAN-13, AC 2)
Proof: run session | test outcome::before_a_run_the_outcome_holds_only_the_fusion_report ... ok

**C58** - A noise run and a transient fill their sections. (HAN-13, AC 3)
Proof: run session | test outcome::a_noise_run_and_a_transient_fill_their_sections ... ok

**C59** - `Session` offers none of the four getters. (HAN-13, AC 4)
Proof: `! grep -nE 'pub fn (noise_report|statistics|run_timing|fusion_report)\b' crates/piperine-api/src/session.rs`

**C60** - A transient prints `i(<instance>)` of a branch that is no potential source, on its grid. (HAN-14, AC 1)
Proof: run analyses | test flow_terms::a_transient_prints_i_of_an_instance_on_its_grid ... ok

**C61** - A `pss` prints it over the orbit. (HAN-14, AC 2)
Proof: run analyses | test flow_terms::a_pss_prints_i_of_an_instance_over_the_orbit ... ok

**C62** - An `ac` run prints its magnitude and phase. (HAN-14, AC 3)
Proof: run analyses | test flow_terms::an_ac_run_prints_the_magnitude_and_phase_of_i ... ok

**C63** - A `sens` run prints its sensitivity to each param. (HAN-14, AC 4)
Proof: run analyses | test flow_terms::a_sens_run_prints_the_sensitivity_of_i ... ok

**C64** - The divider's current has its closed-form sensitivities. (HAN-14, AC 5)
Proof: run analyses | test flow_terms::the_divider_current_has_its_closed_form_sensitivities ... ok

**C65** - In a transient `i(r1)` is the resistor's voltage over its resistance at every row. (HAN-14, AC 6)
Proof: run analyses | test flow_terms::i_of_a_resistor_is_its_voltage_over_its_resistance_in_a_transient ... ok

**C66** - In `ac` the phasor of `i(r1)` is the resistor's voltage phasor over its resistance. (HAN-14, AC 6)
Proof: run analyses | test flow_terms::i_of_a_resistor_is_its_voltage_over_its_resistance_in_ac ... ok

**C67** - `GAPS.md` lists neither H14 nor S-parameters, Fourier and distortion under H2. (HAN-12, AC 4)
Proof: `! grep -q '^| H14 |' GAPS.md && ! (grep '^| H2 |' GAPS.md | grep -qiE 'S-parameters|Fourier|distortion')`

**C68** - Every bound Python operation has its row and its test. (HAN-15, AC 5)
Proof: run py | test_api_matrix.py::test_every_bound_operation_has_a_matrix_row_and_a_real_test PASSED

**C69** - A run with `fourier` that prints no analog signal gives no table. (HAN-05, AC 6)
Proof: run analyses | test fourier_runs::a_run_that_prints_no_analog_signal_gives_no_table ... ok

**C70** - `noise`, `tf` and `pz` keep their refusal of a flow term. (HAN-14, AC 1)
Proof: run analyses | test flow_terms::noise_tf_and_pz_keep_their_refusal_of_a_flow_term ... ok

**C71** - Every twin prints the bytes it printed before, and `sp_lpf` prints its matrix. (HAN-03, AC 16)
Proof: run cli | test analyses::sp_prints_its_header_and_table_and_writes_the_csv ... ok
Proof: run twins | test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

**C72** - The Book's command-line chapter shows an `sp` run, a `fourier` run and the `opvars` table, each held to the binary. (HAN-12, AC 1)
Proof: run book | test cli::the_sp_run_of_the_chapter_prints_its_s_matrix ... ok
Proof: run book | test cli::the_fourier_run_of_the_chapter_prints_its_harmonics ... ok
Proof: run book | test cli::info_of_the_chapter_lists_its_operating_point_variables ... ok

**C73** - The Book's host chapter shows the outcome read in Rust and in Python. (HAN-12, AC 2)
Proof: run book | test host::the_outcome_of_the_chapter_holds_its_fourier_tables ... ok


---

## Handoff

**Dispatched:** nothing yet.
**Next step:** the user answers Questions A and B of `spec.md` and approves this breakdown; then T1, on the head that holds `spec-closure`, `spice-models` and phases 0 and 1 of `sweeps-montecarlo-optimization`.
**Book review:** pending (T36).
