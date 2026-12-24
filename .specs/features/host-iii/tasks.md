# Host III Tasks

## Execution Protocol (MANDATORY - do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the per-task cycle, check_proofs, the Verifier and the gates, with the one change the user fixed (below): lanes write without cargo and one lane builds.

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/host-iii/design.md`
**Spec**: `.specs/features/host-iii/spec.md`
**Status**: Draft - the spec was approved 2026-11-18 and refreshed 2026-12-23; this breakdown and R1 to R7 of the spec wait for the user
**Starts**: after `spec-closure`, `sweeps-montecarlo-optimization` and `host-analyses` are merged. The five solver lanes (digital, protocol, transient, node, last-instant) need only phases 0 and 1 of the siblings and the solver tasks already on `origin/hw-solver` and `origin/hw-terms`.
**Worktree**: `/home/keslarek/Git/piperine-host-iii`, branch `feature/host-iii`. `CARGO_TARGET_DIR=/var/tmp/piperine-target-host-iii CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, `PIPERINE_CACHE_DIR=/var/tmp/piperine-cache-host-iii`, every cargo run under `nice` and `systemd-run --user --scope -p CPUQuota=300%`.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run digital**: `cargo test -p piperine-digital-solver --test engine`
**Run protocol**: `cargo test -p piperine-solver --test protocol`
**Run transient**: `cargo test -p piperine-solver --test transient`
**Run host**: `cargo test -p piperine-api --test host`
**Run records**: `cargo test -p piperine-api --test records`
**Run twins**: `cargo test -p piperine-cli --test twins`
**Run parity**: `cargo test -p piperine-parity --test parity -- last_instant::`
**Run integrated**: `cargo test -p piperine --test integrated`
**Run buck**: `cargo test -p piperine --test buck_scenarios -- startup`
**Run py**: `rm -f /var/tmp/piperine-host-iii-wheels/*.whl && CARGO_TARGET_DIR=/var/tmp/piperine-target-host-iii-python CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 /var/tmp/piperine-python-venv/bin/maturin build --manifest-path /home/keslarek/Git/piperine-host-iii/crates/piperine-python/Cargo.toml --features python -o /var/tmp/piperine-host-iii-wheels && /var/tmp/piperine-python-venv/bin/pip install --force-reinstall --no-deps /var/tmp/piperine-host-iii-wheels/*.whl && cd /var/tmp && /var/tmp/piperine-python-venv/bin/pytest -v -p no:cacheprovider --ignore=/home/keslarek/Git/piperine-host-iii/crates/piperine-python/tests/test_setup.py /home/keslarek/Git/piperine-host-iii/crates/piperine-python/tests`
**Run book**: `cargo test -p piperine --test book`

## Execution model (fixed by the user, 2026-12-22)

- **Sonnet implements, Opus verifies; Opus implements the delicate tasks**, marked in their Executor line: T3, T5 to T13, T15 to T17, T21. After three failed verifications of a task, Opus takes it.
- **No cargo before T34.** Phase 1 writes the contract and a second agent reads it (T4). Each lane then writes its whole batch in its own worktree (`/home/keslarek/Git/piperine-host-iii-<lane>`, branch `host-iii/<lane>`), one commit per task. T34 is the first build.
- **The full gate runs once**, in T38. A rerun reruns only what failed.
- **Rules every lane brief carries**: no `git stash`, no `reset --hard`, no `checkout -- .`, no force-push, no `pkill`; never kill a process the lane did not start; scratch in `/var/tmp`; no new test target (tests are modules of the targets named here); no tolerance outside `ToleranceContract`, and none added; no free function, no macro, a doc comment on every item; a file outside the list of the lane is not edited: the lane stops and reports.

**The names of the day.** Three features land first and rename things. T1 writes the map in `baseline.md`; where a task names a file that moved, the file of `baseline.md` is meant.

**Taken from `spec-closure`.** Its check C270 (STRM-01 AC 5) is check C5 here, with the same test name and target; the rest of its T383 is T22 (the record) and T32 (the held-back sentence of Part VI §19 rule 15).

**Tasks an answer changes.** R1 other than (a): T9, T12, check C19, and about three tasks more. R2: T20, T21, checks C66 and C67. R3: T28, T29. R4: T13, check C46. R5: T10. R6: T23, check C61. R7: T22, T32, check C5.

---

## Test Coverage Matrix

> From `CLAUDE.md`, `crates/piperine-repository-guards/data/target_plan.tsv` (no new target) and the oracles of `design.md`.

| Code layer | Required test type | Coverage expectation | Location pattern | Run command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Digital engine: overlay, queue, watches, landing | integration over hand-written devices | each rule of `design.md`, sections 1 and 2; exact bytes and microsteps | `crates/piperine-digital-solver/tests/engine/{force,host_watch}.rs` | `Run digital` |
| Protocol | scripted sides | exact call lists, a pause in each stage | `crates/piperine-solver/tests/protocol/protocol_pause.rs` | `Run protocol` |
| Transient, node force, last instant | integration over ABI devices | closed forms; byte equality where the spec says exactly | `crates/piperine-solver/tests/transient/{live,host_crossing,node_force,last_instant}.rs` | `Run transient` |
| Host API | integration over MSL source | every criterion, every refusal by code and named path | `crates/piperine-api/tests/host/*.rs`, `tests/records/streams.rs` | `Run host`, `Run records` |
| Parity | ngspice | `ToleranceContract` classes | `crates/piperine-parity/tests/parity/last_instant.rs` | `Run parity`, `Run twins` |
| Whole designs | end to end | one small design by default, S1 in the buck stage | `tests/integrated/mode_sequence.rs`, `tests/buck_scenarios.rs` | `Run integrated`, `Run buck` |
| Python host | installed-package pytest | each bound member; the surface and matrix gates | `crates/piperine-python/tests/test_host_iii.py` | `Run py` |
| Book and documents | listing tests, greps | each listing held; one inventory row each | `tests/book/host.rs` | `Run book` |

## Gate Check Commands

| Gate | When | Commands |
| ---- | ---- | -------- |
| lane | T1 to T33, T39 | none: no cargo. `check_commit.py --message` before each commit |
| phase | T34, T35 | the Build line, then the `Run` lines the task names |
| proofs | T36, T37 | `check_proofs.py host-iii`; the bench alone on the machine |
| full | T38, once | the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace`; the buck stage of that README; `Run py`; `validate_verification.py host-iii` |

---

## Execution Plan

### Phase 1: The contract (one lane, serial, no cargo)

What two lanes would otherwise both edit: types, traits, `mod` lines, the split of `adapters.rs`.

```
T1 -> T2
T1 -> T3
T2 -> T4
T3 -> T4
```

### Phase 2: The lanes (fifteen, parallel, no cargo)

Every lane starts from the head T4 records. An arrow is two tasks of one lane; tasks with no arrow are written in number order.

```
T5 -> T6
T6 -> T7
T7 -> T8
T9 -> T10
T11 -> T12
T12 -> T13
T14 -> T15
T15 -> T39
T16 -> T17
T18 -> T19
T19 -> T20
T30 -> T31
```

| Lane | Tasks | Files (only this lane edits them after T4) |
| ---- | ----- | ------------------------------------------ |
| digital | T5 to T8 | `crates/piperine-digital-solver/`, `analyses/adapters/digital.rs`, `crates/piperine-solver/tests/host/host_watch.rs` |
| protocol | T9, T10 | `crates/piperine-solver/src/protocol/`, `crates/piperine-solver/tests/protocol/` |
| transient | T11 to T13 | `analyses/transient.rs`, `analyses/transient/`, `analyses/solver.rs`, `analyses/adapters/{transient,hooks}.rs`, `crates/piperine-solver/tests/transient/{live,host_crossing}.rs` |
| node | T14, T15, T39 | `crates/piperine-solver/src/circuit/`, `crates/piperine-analog-solver/src/device/{force,assembly,small_signal}.rs`, `crates/piperine-solver/tests/transient/node_force.rs` |
| last-instant | T16, T17 | `analyses/{last_instant,dc,ac,noise}.rs`, `analyses/adapters/equilibrium.rs`, `crates/piperine-analog-solver/src/device/analysis_mark.rs`, `crates/piperine-solver/tests/transient/last_instant.rs` |
| actions | T18 to T20 | `crates/piperine-api/src/session/{host,source,host_write,paths,top_ports,force,waits}.rs`, `crates/piperine-api/tests/host/{actions_at,force,waits}.rs` |
| session | T21 | `crates/piperine-api/src/{session,fusion}.rs`, `session/{live,transient,run}.rs`, `crates/piperine-api/tests/host/sequencing.rs` |
| observe | T22 | `crates/piperine-api/src/{recorder,record,record_file,table_file,run_sink}.rs`, `crates/piperine-api/tests/host/observe.rs`, `tests/records/streams.rs` |
| surface | T23 | `crates/piperine-api/src/{failure,advanced}.rs`, `failure/report.rs`, `crates/piperine-api/tests/host/codes.rs` |
| instant-api | T24, T25 | `crates/piperine-api/src/session/{last_instant,read}.rs`, `probe.rs`, `crates/piperine-api/tests/host/{last_instant,reads}.rs` |
| oracles | T26 | `crates/piperine-parity/tests/parity/last_instant.rs`, `crates/piperine-api/tests/host/continuation.rs` |
| callers | T27 | `crates/piperine-parity/src/`, the callers `baseline.md` lists |
| scenarios | T28, T29 | `tests/buck_scenarios.rs`, `tests/integrated/mode_sequence.rs`, `examples/buck/README.md` |
| python | T30, T31 | `crates/piperine-python/`, but `tests/test_book.py` |
| docs | T32, T33 | `docs/`, `tests/book/`, `crates/piperine-python/tests/test_book.py` |

### Phase 3: Merge and build (one lane)

The first build. Merge order: digital, node, protocol, transient, last-instant, observe, surface, actions, session, instant-api, callers, oracles, scenarios, python, docs.

```
T34 -> T35
```

### Phase 4: Verification

After the build and the Book review.

```
T36 -> T37
```

### Phase 5: Close

Once.

```
T38
```

---

## Task Breakdown

### Phase 1: The contract (one lane, serial, no cargo)

#### T1: The base and the names of the day

**What**: On the head that holds `spec-closure` and both siblings: the map from every file, type and method `design.md` names to its name now; the head; every caller of `set_at`, `set_text`, `drive_pattern`, `source_at`, `Session::circuit` and `Session::ir`, by path and line; where the warning record of `spec-closure` T366 is made; the state of `terms_evaluated`, `evaluate_recorded_terms` and `CancelToken`. Correct the contract section of `design.md` where the base differs, listing each correction.

**Where**: `.specs/features/host-iii/baseline.md`
**Also touches**: `design.md`, where a name moved
**Depends on**: nothing
**Requirement**: HIII-16
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every name of the contract exists on the base, or is marked new
- [ ] `git grep` of the six methods gives no line outside the caller list

**Tests**: a document: its two greps are recorded in it with their output
**Gate**: lane

**Commit**: `docs(specs): the base of host-iii and its names`

---

#### T2: The host contract and its scaffolds

**What**: Every line of `design.md` "piperine-api": the types of `run_control.rs`, `RunSink::{row, progress}`, `CancelToken::reset`, `Code`, `Advanced`, `FusionOff::Interactive`, and the signatures of `Session`, each new one refusing `P0001` with the task that writes it. `SessionState::refuse(call)` and its table are written here. The four old methods stay until T18.

**Where**: `crates/piperine-api/src/run_control.rs`
**Also touches**: `crates/piperine-api/src/{lib,prelude,session,run_sink,failure,cancel,advanced,fusion}.rs`; empty `session/{live,force,waits,read,last_instant}.rs`; the `mod` lines and `//!` headers of every new test module this file names
**Depends on**: T1
**Requirement**: HIII-16, HIII-17
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] each signature equals the one in `design.md`, character for character
- [ ] every `mod` line two lanes would otherwise add exists
- [ ] each scaffold refusal names its task

**Tests**: unit, inline in `run_control.rs`: `each_state_refuses_the_calls_of_the_table`, over the table of `design.md`
**Gate**: lane

**Commit**: `feat(api): the shapes of an interactive run`

---

#### T3: The solver contract, `Send` and two mechanical splits

**What**: Every line of `design.md` "piperine-solver" and "piperine-digital-solver", scaffolded. Split `adapters.rs` by side, moving code only, so that three lanes own three files. Split `SolveEnvironment::is_static` into `is_static` (what a device reads) and `equilibrium` (what the solver uses, `Assembly::accept` first), both set as today. The `Rc` tables of `Tolerances` become `Arc`; `Settled` becomes `Arc<Mutex>`.

**Where**: `crates/piperine-solver/src/protocol/sides.rs`
**Also touches**: `crates/piperine-solver/src/protocol/transient.rs` (`Ended`); `analyses/adapters.rs` split into `analyses/adapters/{digital,equilibrium,transient,hooks}.rs`; `analyses/transient/live.rs`, `analyses/last_instant.rs`; `crates/piperine-digital-solver/src/host_watch.rs`; `crates/piperine-analog-solver/src/tolerances.rs`; every `SolveEnvironment { .. }` of the workspace
**Depends on**: T1
**Requirement**: HIII-05, HIII-12, HIII-19
**Lane**: contract
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] no behaviour changes: each moved item is the same text
- [ ] each constructor of `SolveEnvironment` sets both fields to the value of today
- [ ] no `Rc` is left in a type `Session` holds between calls

**Tests**: the existing suites of the three solver crates, run in T34; the scripted sides of `protocol_*` implement the new trait methods
**Gate**: lane

**Commit**: `refactor(solver): the shapes of a transient run in pieces`

---

#### T4: The contract is read against the code

**What**: No compiler has seen the contract. Read each signature against the code it calls and each caller it breaks: imports, the lifetime of `HostHands`, object safety, exhaustive matches on `FusionOff` and `SideLandingCause`, visibility across crates. Write the findings and their fix commits.

**Where**: `.specs/features/host-iii/baseline.md`
**Also touches**: the files of T2 and T3, by fix commits of those tasks
**Depends on**: T2, T3
**Requirement**: HIII-05, HIII-16
**Lane**: contract
**Executor**: **Opus**, not the author of T2 or T3

**Done when**:
- [ ] each lane can name every type it calls and where it is
- [ ] every finding has a fix commit
- [ ] the head the lanes are cut from is recorded

**Tests**: a reading; the first build is T34
**Gate**: lane

**Commit**: `docs(specs): the contract of host-iii is read`

---

### Phase 2: The lanes (fifteen, parallel, no cargo)

#### T5: A force lies over a net in the store

**What**: `design.md`, "A force and the levelized order". `ForceOverlay` holds, per forced net or element, the bytes under. `Store::write` and `write_element` divert to it; `Store::written` reads the value under; the undo is journaled; a clone copies it; an empty overlay costs one test.

**Where**: `crates/piperine-digital-solver/src/force_overlay.rs`
**Also touches**: `crates/piperine-digital-solver/src/{store,array,journal}.rs`, `tests/engine/force.rs`
**Depends on**: T4
**Requirement**: HIII-01
**Lane**: digital
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] a write to a forced net changes the value under and reports no change
- [ ] a rewind takes back a force, a release and a write under a force
- [ ] an array element is forced alone

**Tests**: engine `force::{a_write_under_a_force_reports_no_change, a_rewind_takes_back_a_force, one_element_is_forced_alone}`, exact bytes
**Gate**: lane

**Commit**: `feat(digital): a force lies over a net in the store`

---

#### T6: A force is an entry of the queue

**What**: `PendingKind::{Commit, Force, Release}`, applied after the commits of its microstep; `EngineDigital::{host_force, host_release}`; the observations `Force` and `Release`. The three readers of a base value (`apply_due`, the fill of `invoke`, `RelaxGroup::snapshot`) use `Store::written`.

**Where**: `crates/piperine-digital-solver/src/queue.rs`
**Also touches**: `crates/piperine-digital-solver/src/{run,engine,observe}.rs`, `tests/engine/force.rs`
**Depends on**: T5
**Requirement**: HIII-01
**Lane**: digital
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] a force at `t` is visible at microstep 0 and fires `changed()` when the value moves
- [ ] a partial commit under a force never copies forced bytes
- [ ] a cycle through a forced net settles on it
- [ ] the order of functions and reactions is that of the run whose writers gave the forced value

**Tests**: engine `force::{a_forced_carrier_holds_and_its_change_fires, a_release_gives_what_the_drives_resolve_to, a_second_force_replaces_and_one_release_ends, a_partial_commit_under_a_force_keeps_the_drives_value, a_relaxing_cycle_settles_on_the_forced_net, the_level_order_is_unchanged}`
**Gate**: lane

**Commit**: `feat(digital): the host forces and releases a net`

---

#### T7: The engine watches nets for the host

**What**: `design.md`, "Waits". Each watch keeps its own copy of the last bytes; it is tested at the end of each microstep, after functions and reactions; a watched quiet net keeps the instant running; the instant suspends at `(t, n + 1)`; the outcome holds every watch that fired; the stop tick suspends after microstep 0.

**Where**: `crates/piperine-digital-solver/src/host_watch.rs`
**Also touches**: `crates/piperine-digital-solver/src/engine/instant.rs`, `tests/engine/host_watch.rs`
**Depends on**: T6
**Requirement**: HIII-06
**Lane**: digital
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] each condition fires at the microstep of the change and at no other
- [ ] a watch on a net nobody reads works
- [ ] a suspended instant resumed with no action gives the commits of one never suspended

**Tests**: engine `host_watch::{a_change_an_edge_and_a_value_fire_at_their_microstep, a_record_watch_fires_after_the_reactions, a_quiet_net_is_watched, a_suspended_instant_resumed_gives_the_same_commits}`
**Gate**: lane

**Commit**: `feat(digital): the engine suspends on what a host watches`

---

#### T8: A look-ahead lands before a watched instant

**What**: `LandingTest` lands for a watch with cause `HostWaiter` and for the stop tick with `HostStop`; a record watch rewinds after the reactions; the `Declared` rule is not switched on. The adapter implements the new methods of `DigitalSide`.

**Where**: `crates/piperine-digital-solver/src/landing.rs`
**Also touches**: `crates/piperine-digital-solver/src/engine/advance.rs`, `crates/piperine-solver/src/analyses/adapters/digital.rs`, `crates/piperine-solver/tests/host/host_watch.rs`
**Depends on**: T7
**Requirement**: HIII-06
**Lane**: digital
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] no instant lands that would not without the watch, but the one that fires it
- [ ] a watched instant is no time point; a stop tick is one

**Tests**: engine `host_watch::a_look_ahead_lands_only_where_a_watch_fires`; solver host `host_watch::a_watch_lands_the_step_and_is_no_time_point`
**Gate**: lane

**Commit**: `feat(solver): a host watch lands the analog step`

---

#### T9: A step in progress is a value

**What**: `design.md`, "A pause inside an instant". `StepInProgress` and `InstantStage`; the locals of `transient_loop` become fields; the loop finishes the step in progress first; each stage runs until quiet, a host stop, or the next stage. The order of calls to the two sides is that of today.

**Where**: `crates/piperine-solver/src/protocol/transient/instant_stage.rs`
**Also touches**: `crates/piperine-solver/src/protocol/{transient,step}.rs`, `protocol/transient/{host,retake}.rs`, `crates/piperine-solver/tests/protocol/protocol_pause.rs`
**Depends on**: T4
**Requirement**: HIII-05
**Lane**: protocol
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] the existing `protocol_*` tests pass, edited only for the new trait methods
- [ ] a pause in the rounds, in a retake and in the settle phase each resume at the next microstep
- [ ] no step is attempted twice

**Tests**: protocol `protocol_pause::{a_pause_in_the_rounds_resumes_at_the_next_microstep, a_pause_in_a_retake_resumes, a_pause_in_the_settle_phase_resumes, the_calls_to_both_sides_are_those_of_an_unpaused_run}`, scripted sides, exact call lists
**Gate**: lane

**Commit**: `refactor(solver): a step in progress is a value`

---

#### T10: Pauses at time 0, at a stop, at a cancel and at the end

**What**: Watches of time 0 are reported once, after the operating point settled; several that fired give the lowest index; the stop of `until` pauses after the whole instant; `refuse_cancelled` pauses a live run; the settle commits held at the stop are kept until the run is finished; a `finish` ends for good.

**Where**: `crates/piperine-solver/src/protocol/transient/operating_point.rs`
**Also touches**: `crates/piperine-solver/src/protocol/transient.rs`, `crates/piperine-solver/tests/protocol/protocol_pause.rs`
**Depends on**: T9
**Requirement**: HIII-07, HIII-10, HIII-17
**Lane**: protocol
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] a wait at time 0 sees settled values
- [ ] the lowest index wins among the waits of one microstep
- [ ] settle commits of the old stop land at the first time point after it
- [ ] a run that is not live still ends with `AnalogError::Cancelled`

**Tests**: protocol `protocol_pause::{a_wait_at_time_zero_is_reported_after_the_operating_point, the_first_given_wait_is_reported, settle_commits_wait_for_the_first_point_after_the_stop, a_cancel_pauses_a_live_run}`
**Gate**: lane

**Commit**: `feat(solver): a run pauses at time 0, at a stop and at its end`

---

#### T11: A host arms a crossing

**What**: `design.md`, "Crossings a host arms": the armed list beside the watches of the devices, the same estimator, the `ttol` of the run, falling by negation, either by both; the accepted step gives the indices.

**Where**: `crates/piperine-solver/src/analyses/transient/host_crossing.rs`
**Also touches**: `crates/piperine-solver/src/analyses/transient/{attempt,step_control}.rs`, `analyses/adapters/transient.rs`, `crates/piperine-solver/tests/transient/host_crossing.rs`
**Depends on**: T4
**Requirement**: HIII-06
**Lane**: transient
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] the crossing is late by at most `ttol` plus one tick
- [ ] the earlier of a `cross` of a device and an armed one lands first
- [ ] with none armed the step ends are those of today

**Tests**: transient `host_crossing::{an_rc_crosses_half_a_volt_at_ln_two, a_falling_crossing_is_located, the_earlier_of_two_crossings_lands}`; oracle `1 ms * ln 2`
**Gate**: lane

**Commit**: `feat(solver): a crossing the host arms is located`

---

#### T12: The run lives between two calls

**What**: `design.md`, "Re-entry: what stays between two calls". `LiveTransient::{new, advance, act, at, view, circuit, finish}`; `from_parts` and `into_parts` by exhaustive destructuring, `terms_evaluated` among the parts; `TransientSolver::solve` is begin, advance, finish over the same code.

**Where**: `crates/piperine-solver/src/analyses/transient/live.rs`
**Also touches**: `crates/piperine-solver/src/analyses/transient.rs`, `crates/piperine-solver/src/analyses/transient/{options,system}.rs`, `analyses/solver.rs`, `analyses/adapters/hooks.rs`, `crates/piperine-solver/tests/transient/live.rs`
**Depends on**: T11
**Requirement**: HIII-05, HIII-17
**Lane**: transient
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] a run paused at every accepted step gives the discrete state of an unpaused run bit for bit
- [ ] the view of a paused run reads the flow of a term
- [ ] `LiveTransient` is `Send`

**Tests**: transient `live::{a_run_paused_at_every_step_keeps_its_discrete_state, a_paused_run_reads_the_flow_of_a_term, a_cancelled_run_goes_on, a_failed_run_stays_failed, a_live_transient_is_send}`
**Gate**: lane

**Commit**: `feat(solver): a transient lives between two calls`

---

#### T13: The stop moves

**What**: `LiveTransient::extend`: the tick of the new stop, `tfinal`, the time loop, the default largest step (the new stop over 100 unless one was given), the epoch of a run past 2^52 ticks. `design.md`, "The first row": no step is made at the old stop again, and the flow of every term, a `DDT` one included, is there at the first new step.

**Where**: `crates/piperine-solver/src/analyses/transient/stop.rs`
**Also touches**: `crates/piperine-solver/src/analyses/transient/live.rs`, `crates/piperine-solver/tests/transient/live.rs`
**Depends on**: T12
**Requirement**: HIII-10, HIII-11
**Lane**: transient
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] nothing of time 0 runs again
- [ ] a stop not after the last instant is refused
- [ ] a run continued past an epoch keeps its ticks
- [ ] no flow reads `None` at the old stop or at the first step after it

**Tests**: transient `live::{a_continued_run_commits_no_initial_value, a_continued_run_crosses_an_epoch, the_flow_of_a_term_is_there_at_the_first_new_step}`; the capacitor current of the RC, `exp(-t/RC) * 1 mA`
**Gate**: lane

**Commit**: `feat(solver): a finished transient goes on to a later stop`

---

#### T14: A forceable node has a row of its own

**What**: `design.md`, "A node force", the bind: `CircuitInstance::forceable` records the node in the recipe and re-binds; the branch unknown `force(<node>)` and the net `$force:<node>` are appended last; both are hidden from metadata, print defaults and sinks.

**Where**: `crates/piperine-solver/src/circuit/instance.rs`
**Also touches**: `crates/piperine-solver/src/circuit/{bind,net,introspect}.rs`, `crates/piperine-solver/tests/transient/node_force.rs`
**Depends on**: T4
**Requirement**: HIII-02
**Lane**: node
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] no index of an existing unknown moves
- [ ] with no forceable node the netlist is that of today
- [ ] `gnd` is refused

**Tests**: transient `node_force::{a_forceable_node_appends_one_unknown, no_forceable_node_leaves_the_netlist}`
**Gate**: lane

**Commit**: `feat(solver): a forceable node is bound with its own row`

---

#### T15: The force row is stamped in every analysis

**What**: The row pair in `assemble` and `assemble_ac`: `v = value` when on, `i = 0` when off; a change of the net is a jump the step reads; the failure of a loop names the node.

**Where**: `crates/piperine-analog-solver/src/device/force.rs`
**Also touches**: `crates/piperine-analog-solver/src/device/{assembly,small_signal}.rs`, `crates/piperine-solver/tests/transient/node_force.rs`
**Depends on**: T14
**Requirement**: HIII-02
**Lane**: node
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] the released node carries no current
- [ ] a force inside a rejected step is taken back
- [ ] `E0503` names `force(<node>)`

**Tests**: transient `node_force::{a_forced_node_holds_its_voltage, a_released_node_carries_no_current, a_force_across_a_source_is_singular_and_names_the_node}`; oracle: the RC of `design.md`
**Gate**: lane

**Commit**: `feat(analog): the host holds a node at a voltage`

---

#### T16: A point at the last instant, and its undoing

**What**: `design.md`, "An analysis at the last instant", steps 1, 2 and 4: save, `DcSolver::at_instant`, `op` and `dc`, restore after success, failure and cancel. `is_static` is false for reactions and devices, `equilibrium` true.

**Where**: `crates/piperine-solver/src/analyses/last_instant.rs`
**Also touches**: `crates/piperine-solver/src/analyses/dc.rs`, `analyses/adapters/equilibrium.rs`, `crates/piperine-analog-solver/src/device/analysis_mark.rs` (new: the slots, the last evaluations and the stage the snapshot does not hold), `crates/piperine-solver/tests/transient/last_instant.rs`
**Depends on**: T4
**Requirement**: HIII-12, HIII-13
**Lane**: last-instant
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] nothing in the queue comes due
- [ ] Newton starts from the final solution
- [ ] every saved part is put back: engine, assembly, slots, evaluations, stage, host writes, recipe values, Newton rows
- [ ] the flow of every term reads as before the analysis

**Tests**: transient `last_instant::{an_operating_point_keeps_the_time_and_the_queue, a_sweep_starts_from_the_discrete_state, the_state_is_restored_byte_for_byte, a_failed_analysis_restores_too, the_flows_survive_an_analysis}`
**Gate**: lane

**Commit**: `feat(solver): an equilibrium at the last instant of a run`

---

#### T17: Small signal at the last instant

**What**: `AcSolver::at_point` and `NoiseSolver::at_point` take a solved point; the time of the environment is that of the instant; `is_static` is false.

**Where**: `crates/piperine-solver/src/analyses/ac.rs`
**Also touches**: `crates/piperine-solver/src/analyses/{noise,last_instant}.rs`, `crates/piperine-solver/tests/transient/last_instant.rs`
**Depends on**: T16
**Requirement**: HIII-12
**Lane**: last-instant
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] no second operating point is solved
- [ ] `now()` in the sweep is the instant

**Tests**: transient `last_instant::{ac_linearizes_around_the_last_solution, noise_at_an_instant_of_a_divider_is_the_closed_form}`
**Gate**: lane

**Commit**: `feat(solver): ac and noise at the last instant of a run`

---

#### T18: One `set` and one `drive`

**What**: `set` and `drive` over `HostValue` and `At`, absorbing `set_at`, `set_text`, `drive_pattern` and `source_at`, which are removed. The actions become a queue a live run reads; while suspended `Now` is `(t, n + 1)`; derived params are recomputed from the values of now.

**Where**: `crates/piperine-api/src/session/host.rs`
**Also touches**: `crates/piperine-api/src/session/{source,host_write,paths,top_ports}.rs`, `crates/piperine-api/tests/host/actions_at.rs`
**Depends on**: T4
**Requirement**: HIII-09, HIII-16
**Lane**: actions
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every check, code and order of the four old methods is kept
- [ ] a structural set while suspended is `E0803`
- [ ] a refused action changes nothing

**Tests**: host `actions_at::{an_action_now_lands_at_the_next_microstep, an_action_later_lands_as_one_given_before_the_run, a_structural_set_while_suspended_is_e0803, one_set_and_one_drive_replace_four_calls}`
**Gate**: lane

**Commit**: `feat(api): one set and one drive take a value and a time`

---

#### T19: Force and release at the host

**What**: `forceable`, `force`, `release`: the path is a carrier, an element or a named node; the value is read as `drive` reads one; every refusal of AC 6 to 9, 15 and 16, by code and by the names it carries.

**Where**: `crates/piperine-api/src/session/force.rs`
**Also touches**: `crates/piperine-api/tests/host/force.rs`
**Depends on**: T18
**Requirement**: HIII-04
**Lane**: actions
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] a release with no force before it is refused with nothing changed
- [ ] a scheduled force makes a later release valid

**Tests**: host `force::*`: the tests Checks names for AC 1, 3, 6 to 11, 13, 15 and 16
**Gate**: lane

**Commit**: `feat(api): force and release`

---

#### T20: Waits are resolved against the metadata

**What**: `Wait` to `HostWait`: carriers and elements; a stream by its global name, whichever instances write it, `sim` included; `v(<path>)` and `v(<a>, <b>)`; a value to its bytes; the refusals `E0801`, `E0802` and `P0014`.

**Where**: `crates/piperine-api/src/session/waits.rs`
**Also touches**: `crates/piperine-api/tests/host/waits.rs`
**Depends on**: T19
**Requirement**: HIII-06, HIII-20
**Lane**: actions
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] a wait is refused before anything runs
- [ ] the message names the index and the path

**Tests**: host `waits::*`: the tests Checks names for AC 20 to 26 and 67
**Gate**: lane

**Commit**: `feat(api): a wait names what the run stops on`

---

#### T21: The session runs in pieces

**What**: `design.md`, "The API's part": `RunStage`; `run_until`, `run`, `state`, `continue_to`, `table`; the re-bind with members of the first interactive call, the actions given again; the failure a session ended with; `Session: Send`.

**Where**: `crates/piperine-api/src/session/live.rs`
**Also touches**: `crates/piperine-api/src/{session,fusion}.rs`, `crates/piperine-api/src/session/{transient,run}.rs`, `crates/piperine-api/tests/host/sequencing.rs`
**Depends on**: T4
**Requirement**: HIII-05, HIII-07, HIII-10, HIII-16, HIII-19, HIII-20
**Lane**: session
**Executor**: **Opus** implements (delicate), another Opus verifies

**Done when**:
- [ ] `run` is `run_until` with no wait and no stop
- [ ] each call in each state answers as the table of `design.md`
- [ ] the re-bind runs no `rustc`

**Tests**: host `sequencing::*`: the tests Checks names for AC 17, 19, 27 to 31, 38, 40, 42 to 44, 57 to 60, 65 and 66
**Gate**: lane

**Commit**: `feat(api): a session runs in pieces`

---

#### T22: The sink sees rows, progress and the force records

**What**: The recorder is lent per call, holds its rows as a `Table`, and has `extend_stop` and `close`; `row` is called when a row is settled; `progress` at each accepted step. **The rest of `spec-closure` T383**: a force and a release are records of `sim` (`kind`, `target`, `value`), on the path of the warning record of its T366.

**Where**: `crates/piperine-api/src/recorder.rs`
**Also touches**: `crates/piperine-api/src/{record,record_file,table_file,run_sink}.rs`, `crates/piperine-api/tests/host/observe.rs`, `crates/piperine-api/tests/records/streams.rs`
**Depends on**: T4
**Requirement**: HIII-03, HIII-11, HIII-17
**Lane**: observe
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the rows the sink got equal the table
- [ ] a grid row is made once across a continuation, with the flow of a term in it
- [ ] a rejected step delivers a force record once
- [ ] `spec-closure` C270 holds: `streams::strm01_ac5_simulator_writes_record_own_force_record_run`

**Tests**: records `streams::strm01_ac5_simulator_writes_record_own_force_record_run`; host `observe::{the_sink_gets_the_rows_of_the_table, progress_counts_the_accepted_steps, a_cancelled_run_is_resumed, a_rejected_step_records_a_force_once, a_continued_grid_repeats_no_row_and_misses_no_cell}`
**Gate**: lane

**Commit**: `feat(api): a sink sees rows, progress and force records`

---

#### T23: A failure has a code; the circuit is advanced

**What**: `Failure::code()` for every variant with a code; `Advanced::{circuit, ir}`, and the two methods of `Session` become `pub(crate)`.

**Where**: `crates/piperine-api/src/failure.rs`
**Also touches**: `crates/piperine-api/src/{advanced,failure/report}.rs`, `crates/piperine-api/tests/host/codes.rs`
**Depends on**: T4
**Requirement**: HIII-21
**Lane**: surface
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] no variant with a code answers `None`
- [ ] the text of no failure changes

**Tests**: host `codes::{each_failure_gives_its_code, the_circuit_is_reached_through_advanced}`
**Gate**: lane

**Commit**: `feat(api): a failure gives its code`

---

#### T24: `analyze_here`

**What**: The request of `op`, `dc`, `ac` or `noise` to `InstantAnalysis`; the tables of the existing runners; the refusals; the session is `Finished` as before, whatever happened, a cancel included.

**Where**: `crates/piperine-api/src/session/last_instant.rs`
**Also touches**: `crates/piperine-api/tests/host/last_instant.rs`
**Depends on**: T4
**Requirement**: HIII-12, HIII-13
**Lane**: instant-api
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the columns are those of the same analysis run alone
- [ ] the table and the outcome of the transient are untouched

**Tests**: host `last_instant::*`: the tests Checks names for AC 49 to 51 and 53 to 55
**Gate**: lane

**Commit**: `feat(api): an analysis at the last instant of a run`

---

#### T25: `read`

**What**: A path to a probe to a cell over `LiveTransient::view()`, the flow of a term included; before the run, params and carriers; a `let` not printed is `E0801` saying to print it.

**Where**: `crates/piperine-api/src/session/read.rs`
**Also touches**: `crates/piperine-api/src/probe.rs`, `crates/piperine-api/tests/host/reads.rs`
**Depends on**: T4
**Requirement**: HIII-08
**Lane**: instant-api
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] a read equals the cell a printed column holds
- [ ] reading changes nothing

**Tests**: host `reads::{a_read_gives_the_value_at_the_instant, reads_change_nothing, a_read_before_the_run_gives_params_and_carriers}`
**Gate**: lane

**Commit**: `feat(api): read any path of a suspended run`

---

#### T26: Continuation and last instant against their oracles

**What**: `tran_rc` at 5 time constants then `ac`, against ngspice; `ClockGen` and `tran_rc` continued, against the run in one go with a set at `t1` making the point, and against `1 - exp(-t/RC)`.

**Where**: `crates/piperine-parity/tests/parity/last_instant.rs`
**Also touches**: `crates/piperine-api/tests/host/continuation.rs`
**Depends on**: T4
**Requirement**: HIII-11, HIII-12
**Lane**: oracles
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] classes of `ToleranceContract` only
- [ ] discrete values are compared exactly

**Tests**: parity `last_instant::ac_at_the_last_instant_of_tran_rc_agrees_with_ngspice`; host `continuation::{a_continued_clock_has_the_edges_of_one_run, a_continued_rc_is_the_run_in_one_go, the_default_step_follows_the_new_stop}`
**Gate**: lane

**Commit**: `test(parity): the last instant against ngspice`

---

#### T27: The callers of the old methods

**What**: Every Rust caller moves to `set`, `drive` and `Advanced`. An assertion keeps its value; a test of a removed method keeps its case under the new call.

**Where**: `crates/piperine-parity/src/scenario/run.rs`
**Also touches**: each caller `baseline.md` lists, but the files other lanes own
**Depends on**: T4
**Requirement**: HIII-16
**Lane**: callers
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `git grep` of the six old names finds nothing in the files of the lane
- [ ] no assertion is weakened or dropped

**Tests**: the existing tests of those files, with their values
**Gate**: lane

**Commit**: `refactor(tests): hosts call set and drive`

---

#### T28: Scenario S1 of the buck

**What**: `startup`: `en` high, wait `Equals(mode, Regulate)`, wait `Rise(pgood)`, run to 1.3 ms; the limits of SPEC §10 S1 read from the table and the stops. The callers of the old methods in this file move too.

**Where**: `tests/buck_scenarios.rs`
**Also touches**: `examples/buck/README.md`
**Depends on**: T4
**Requirement**: HIII-14
**Lane**: scenarios
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] each limit of S1 is one assertion
- [ ] no limit is changed; one that fails is reported, not retuned

**Tests**: buck `startup::the_start_up_is_within_the_limits_of_s1`
**Gate**: lane

**Commit**: `test(buck): scenario s1 through the host`

---

#### T29: The same sequence on a small design

**What**: A start-up in miniature: an enable, a mode register, an RC the mode drives, a power-good after a count of clocks; waits on the mode, the edge and a crossing; a force of the enable as a fault, and its release.

**Where**: `tests/integrated/mode_sequence.rs`
**Also touches**: nothing else
**Depends on**: T4
**Requirement**: HIII-14
**Lane**: scenarios
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] each time is computed in the test from the clock and the RC

**Tests**: integrated `mode_sequence::a_small_start_up_is_sequenced_by_the_host`
**Gate**: lane

**Commit**: `test(integrated): a small start-up through the host`

---

#### T30: The Python extension

**What**: `design.md`, "The Python host": the commands of the worker for each new call; the sink that takes the GIL; the signal poll, the cancel, the reset and the interrupt; an exception in a sink.

**Where**: `crates/piperine-python/src/session.rs`
**Also touches**: `crates/piperine-python/src/{control,sink,lib,failure}.rs`
**Depends on**: T4
**Requirement**: HIII-18
**Lane**: python
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] no call holds the GIL while the solver runs
- [ ] an interrupt leaves a `Suspended` session

**Tests**: the pytest of T31 is its proof
**Gate**: lane

**Commit**: `feat(python): the session runs in pieces`

---

#### T31: The Python facade and its tables

**What**: `Wait`, `Stop`, `Instant`, `Progress`, `START`, `NOW` and the methods; the old four go, with the tests that held `run_until`, `force` and `read` absent; each new surface row names its test.

**Where**: `crates/piperine-python/python/piperine/session.py`
**Also touches**: `python/piperine/{control,__init__}.py`, `_piperine.pyi`, `tests/{host_surface,api_cases}.tsv`, `tests/test_host_iii.py`, and the tests that call the old names or assert the new ones absent
**Depends on**: T30
**Requirement**: HIII-18
**Lane**: python
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `host_surface.tsv` has a row for each public item and one reviewed exception, `Advanced`
- [ ] numbers equal those of the Rust host bit for bit

**Tests**: py `test_host_iii.py`: `test_a_crossing_stops_where_the_rust_host_stops`, `test_force_release_and_read`, `test_continue_and_analyze_here`, `test_an_interrupt_leaves_a_run_that_goes_on`, `test_a_sink_that_calls_the_session_is_refused`
**Gate**: lane

**Commit**: `feat(python): waits, force, read and continuation`

---

#### T32: The specification says it

**What**: The changes of `design.md`, "Changes to `docs/spec` and the Book". For Part VI: the sentence on `force` and `release` that `spec-closure` T383 held back (its `amendment/part_vi_io.md`), with the field `value`.

**Where**: `docs/spec/part_viii_host.md`
**Also touches**: `docs/spec/` Part V, Part VI §19 rule 15 and Appendix G; `docs/abi/` Annex D, one sentence
**Depends on**: T4
**Requirement**: HIII-03, HIII-15
**Lane**: docs
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] G.33, G.34 and G.35 are closed with their answers
- [ ] no `await` sketch is left
- [ ] each code `P0012` to `P0014` has a row
- [ ] §19 rule 15 names the three fields

**Tests**: the command of check C73, and the spec corpus of the guards
**Gate**: lane

**Commit**: `docs(spec): what a host waits on, forces and continues`

---

#### T33: The Book shows one sequence

**What**: One section of the host chapter: wait, read, force, release, go on, in Rust and in Python, over a design like that of T29; the rows of the table of calls; the listings that used the old four.

**Where**: `docs/book/content.html`
**Also touches**: `tests/book/{host,modules}.rs`, `tests/book/inventory.tsv`, `crates/piperine-python/tests/test_book.py`
**Depends on**: T4
**Requirement**: HIII-15
**Lane**: docs
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] each listing has an inventory row and a test
- [ ] a term is defined before it is used

**Tests**: book `host::the_sequence_of_the_chapter_prints_its_output`; py `test_book.py::test_the_host_sequence`
**Gate**: lane

**Commit**: `docs(book): a host that waits, reads and forces`

---

### Phase 3: Merge and build (one lane)

#### T34: Merge and build

**What**: Merge the lanes in the order given, build once, run each `Run` line but `buck` once, send each failure to its lane as a fix round, rerun only what failed. Measure the cost of 10 000 pauses of `tran_rc`.

**Where**: `.specs/features/host-iii/baseline.md`
**Also touches**: fix commits named for the task that owns the file
**Depends on**: T8, T10, T13, T15, T17, T20, T21, T22, T23, T24, T25, T26, T27, T28, T29, T31, T32, T33 (the last task of each lane)
**Requirement**: HIII-05, HIII-16
**Lane**: build
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications); a failure in a file of an Opus lane goes to Opus

**Done when**:
- [ ] the Build line has zero warnings
- [ ] every `Run` line but `buck` is green
- [ ] the twins print their old bytes
- [ ] the cost of a pause is recorded

**Tests**: every `Run` line but `buck`
**Gate**: phase

**Commit**: `docs(specs): host-iii is built`

---

#### T35: The trackers, the artifacts and the Book review

**What**: H6 and H19 go; H1 keeps the command line only; the paragraph "Left with `host-iii`" goes. Build the Book, publish both artifacts, ask the user for the Book review.

**Where**: `GAPS.md`
**Also touches**: `ROADMAP.md`; `.specs/features/python-host/spec.md`, the rows this feature closes; `.specs/features/spec-closure/tasks.md`, C270 and T383 marked delivered here; the Book and Spec artifacts
**Depends on**: T34
**Requirement**: HIII-15
**Lane**: build
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `GAPS.md` lists nothing this feature delivered
- [ ] the review of the user is in Handoff in their words

**Tests**: the command of check C74
**Gate**: phase

**Commit**: `docs(gaps): host-iii closes h6 and h19`

---

### Phase 4: Verification

#### T36: Verification

**What**: Judge each check: would its test fail if the claim were false? Three hunts nobody wrote a test for: a pause at every microstep of the designs of `tests/integrated`; a force on each kind of net (a member of a unit, an array element, a relaxing cycle, one with a `where`); two continuations with an analysis between them.

**Where**: `.specs/features/host-iii/verification.md`
**Also touches**: nothing else
**Depends on**: T35
**Requirement**: HIII-01 to HIII-21
**Lane**: verify
**Executor**: **Opus**, author of no task

**Done when**:
- [ ] one verdict per check
- [ ] every finding is closed by a commit

**Tests**: `check_proofs.py host-iii`, once
**Gate**: proofs

**Commit**: `docs(specs): verify host-iii`

---

#### T37: The digital engine is as fast as it was

**What**: `digital_bench` on the base head and on this one, alone on the machine, as `CLAUDE.md` says, with no heavy tier. Report the ratio per case.

**Where**: `.specs/features/host-iii/baseline.md`
**Also touches**: nothing else
**Depends on**: T36
**Requirement**: HIII-01
**Lane**: verify
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] no case is slower than the spread between two runs of the base; if one is, the task goes back to T5

**Tests**: the `GATE` lines of `digital_bench`, before and after
**Gate**: proofs

**Commit**: `docs(specs): the cost of the force overlay`

---

### Phase 5: Close

#### T38: The full gate and the close

**What**: The full gate, once; a rerun reruns only what failed. The STATE row with R1 to R7 as the user answered them.

**Where**: `.specs/STATE.md`
**Also touches**: `.specs/features/host-iii/{proofs,tasks,spec}.md`
**Depends on**: T37
**Requirement**: HIII-01 to HIII-21
**Lane**: close
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the full gate is green
- [ ] `validate_verification.py host-iii` exits 0

**Tests**: the full gate
**Gate**: full

**Commit**: `docs(specs): close host-iii`

---

#### T39: A circuit bound again keeps what the host said

**What**: A defect older than this feature, found by the node lane. A `set` of a structural param, or one a device answers with `RESHAPE`, binds the circuit again, and the new binding lost the run's temperature and every net `write_net` wrote, in silence. The temperature lives in the recipe; the written nets, a held node's among them, are taken over by name; a written net the new structure does not have, or has with another layout, refuses the `set` by name and nothing changes. A param written through a shared net, or by `write_net`, lives in the recipe as any other.

**Where**: `crates/piperine-solver/src/circuit/instance.rs`
**Also touches**: `crates/piperine-solver/src/circuit/{bind,builder}.rs`, `crates/piperine-device-fixtures/src/solver_devices/host_set.rs`, `crates/piperine-solver/tests/host/host_set.rs`
**Depends on**: T15
**Requirement**: HIII-02
**Lane**: node
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] the run's temperature stays, given by the first analysis or by `set_temperature`
- [ ] a written net stays when its id changes
- [ ] a written net that is gone refuses the `set`, naming it, and nothing changes
- [ ] a held node stays held

**Tests**: solver host `host_set::{a_structural_set_keeps_the_run_temperature, a_structural_set_keeps_a_written_net, a_structural_set_that_removes_a_written_net_is_refused, a_structural_set_keeps_a_held_node, a_structural_set_keeps_a_shared_param}`
**Gate**: lane

**Commit**: `fix(solver): a circuit bound again keeps what the host wrote`

---

## Checks

One claim per criterion of the spec: C<n> is criterion n. A proof `run <name>` reads one line of the output of that `Run` line; a proof in backticks is a command that exits 0.

**C1** - A forced carrier has the forced value from microstep 0 of the time given, whatever drives it. (HIII-01, AC 1)
Proof: run host | test force::a_forced_carrier_holds_from_microstep_zero ... ok

**C2** - `changed()` fires at a force and at a release that move the value. (HIII-01, AC 2)
Proof: run digital | test force::a_forced_carrier_holds_and_its_change_fires ... ok

**C3** - A release gives what the drives resolve to: the counter of the oracle reads 20 at 3 us. (HIII-01, AC 3)
Proof: run host | test force::a_counter_held_by_its_enable_counts_twenty ... ok

**C4** - A second force replaces the first and one release ends it. (HIII-01, AC 4)
Proof: run digital | test force::a_second_force_replaces_and_one_release_ends ... ok

**C5** - A force and a release are one `sim` record each, with action, path, value and time. This is `spec-closure` C270. (HIII-03, AC 5)
Proof: run records | test streams::strm01_ac5_simulator_writes_record_own_force_record_run ... ok

**C6** - A release of what is not forced is `P0010` and changes nothing. (HIII-04, AC 6)
Proof: run host | test force::a_release_of_what_is_not_forced_is_p0010 ... ok

**C7** - A force of an unknown path is `E0801`. (HIII-04, AC 7)
Proof: run host | test force::a_path_that_names_nothing_is_e0801 ... ok

**C8** - A force with a value of another type is `E0802` naming both. (HIII-04, AC 8)
Proof: run host | test force::a_value_of_another_type_is_e0802 ... ok

**C9** - A force before now or after the stop is `E0806`. (HIII-04, AC 9)
Proof: run host | test force::a_time_outside_the_run_is_e0806 ... ok

**C10** - A forced node holds its voltage, and after the release the RC recharges by its closed form. (HIII-02, AC 10)
Proof: run host | test force::a_forced_node_holds_and_recharges ... ok

**C11** - A node force and its release are time points and jumps. (HIII-02, AC 11)
Proof: run host | test force::a_node_force_is_a_time_point_and_a_jump ... ok

**C12** - The source of a node that is not forced carries no current. (HIII-02, AC 12)
Proof: run transient | test node_force::a_released_node_carries_no_current ... ok

**C13** - A force that closes a loop of potentials is `E0503` naming the node. (HIII-02, AC 13)
Proof: run host | test force::a_force_across_a_source_is_e0503 ... ok

**C14** - A design with no forceable node prints the bytes it printed. (HIII-02, AC 14)
Proof: run twins | test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok

**C15** - A force of a node not named is `P0013` naming `forceable`. (HIII-04, AC 15)
Proof: run host | test force::a_node_not_named_is_p0013 ... ok

**C16** - `gnd` is `P0010` and an unknown node `E0801` in `forceable`. (HIII-04, AC 16)
Proof: run host | test force::ground_and_unknown_nodes_are_not_forceable ... ok

**C17** - `run_until` stops at the first instant a wait fires and gives index, time and microstep. (HIII-05, AC 17)
Proof: run host | test sequencing::a_run_stops_at_the_first_wait ... ok

**C18** - A resumed run takes no accepted step again. (HIII-05, AC 18)
Proof: run transient | test live::a_run_paused_at_every_step_keeps_its_discrete_state ... ok

**C19** - Any number of stops leaves discrete values and records exact and analog values under `TRAN_VOLTAGE`. (HIII-05, AC 19)
Proof: run host | test sequencing::a_run_with_stops_is_the_run_without ... ok

**C20** - A change, a rise and a fall fire at their `(t, n)`. (HIII-06, AC 20)
Proof: run host | test waits::a_change_and_both_edges_fire_at_their_instant ... ok

**C21** - `Equals` fires at the change to the value, not while it is already held. (HIII-06, AC 21)
Proof: run host | test waits::equals_fires_when_the_carrier_takes_the_value ... ok

**C22** - A record wait fires at its instant and gives the record. (HIII-06, AC 22)
Proof: run host | test waits::a_record_wait_gives_the_record ... ok

**C23** - A time wait fires at microstep 0 and makes a time point. (HIII-06, AC 23)
Proof: run host | test waits::a_time_wait_is_a_time_point ... ok

**C24** - A crossing is located within `ttol` plus one tick of `1 ms * ln 2`. (HIII-06, AC 24)
Proof: run host | test waits::a_crossing_is_located_at_ln_two ... ok

**C25** - A wait on an unknown path or stream is `E0801`. (HIII-06, AC 25)
Proof: run host | test waits::an_unknown_path_is_e0801 ... ok

**C26** - An edge of a number and a value of another type are `E0802`. (HIII-06, AC 26)
Proof: run host | test waits::a_wait_that_does_not_fit_is_e0802 ... ok

**C27** - Of the waits of one instant the first given is reported. (HIII-07, AC 27)
Proof: run host | test sequencing::the_first_given_wait_wins ... ok

**C28** - A stop reached with no wait fired suspends after its instant. (HIII-07, AC 28)
Proof: run host | test sequencing::a_stop_with_no_wait_fired_suspends ... ok

**C29** - A failure while waiting is returned. (HIII-07, AC 29)
Proof: run host | test sequencing::a_failure_while_waiting_is_returned ... ok

**C30** - Every later call on a failed session names that failure. (HIII-07, AC 30)
Proof: run host | test sequencing::a_failed_session_names_its_failure ... ok

**C31** - A `finish` record is the reason of the stop. (HIII-07, AC 31)
Proof: run host | test sequencing::a_finish_record_ends_the_wait ... ok

**C32** - A read gives the value at `(t, n)`, printed or not. (HIII-08, AC 32)
Proof: run host | test reads::a_read_gives_the_value_at_the_instant ... ok

**C33** - Reads change no row, record or later value. (HIII-08, AC 33)
Proof: run host | test reads::reads_change_nothing ... ok

**C34** - An action now lands at `(t, n + 1)`. (HIII-09, AC 34)
Proof: run host | test actions_at::an_action_now_lands_at_the_next_microstep ... ok

**C35** - An action later lands at microstep 0 of its time. (HIII-09, AC 35)
Proof: run host | test actions_at::an_action_later_lands_as_one_given_before_the_run ... ok

**C36** - A structural set while suspended is `E0803`. (HIII-09, AC 36)
Proof: run host | test actions_at::a_structural_set_while_suspended_is_e0803 ... ok

**C37** - Before the run a read gives params and carriers and refuses a node with `P0012`. (HIII-08, AC 37)
Proof: run host | test reads::a_read_before_the_run_gives_params_and_carriers ... ok

**C38** - A continued run keeps time, queue, state and history. (HIII-10, AC 38)
Proof: run host | test sequencing::a_continued_run_keeps_its_queue_and_state ... ok

**C39** - A continuation commits no initial value and fires neither `changed()` nor `init()`. (HIII-10, AC 39)
Proof: run transient | test live::a_continued_run_commits_no_initial_value ... ok

**C40** - `is_static()` is false in a continuation. (HIII-10, AC 40)
Proof: run host | test sequencing::a_continued_run_is_not_static ... ok

**C41** - A settle commit of the old stop lands at the first time point after it. (HIII-10, AC 41)
Proof: run protocol | test protocol_pause::settle_commits_wait_for_the_first_point_after_the_stop ... ok

**C42** - A set or a drive between the two runs is a commit at the old stop. (HIII-10, AC 42)
Proof: run host | test sequencing::an_action_between_two_runs_is_a_commit ... ok

**C43** - A continuation to a stop not later is `E0806`. (HIII-10, AC 43)
Proof: run host | test sequencing::a_stop_not_later_is_e0806 ... ok

**C44** - A run that failed or that a record finished is not continued: `P0012`. (HIII-10, AC 44)
Proof: run host | test sequencing::a_finished_or_failed_run_is_not_continued ... ok

**C45** - A continued run equals the run in one go with `t1` a time point. (HIII-11, AC 45)
Proof: run host | test continuation::a_continued_rc_is_the_run_in_one_go ... ok

**C46** - The default largest step is the new stop over 100. (HIII-11, AC 46)
Proof: run host | test continuation::the_default_step_follows_the_new_stop ... ok

**C47** - A continued grid repeats no row and has every cell, the flow of a term at the first new step included. (HIII-11, AC 47)
Proof: run host | test observe::a_continued_grid_repeats_no_row_and_misses_no_cell ... ok

**C48** - `op` at the last instant keeps the time and the queue and starts from the final solution. (HIII-12, AC 48)
Proof: run transient | test last_instant::an_operating_point_keeps_the_time_and_the_queue ... ok

**C49** - `dc` sweeps from the discrete state of the instant. (HIII-12, AC 49)
Proof: run host | test last_instant::a_dc_sweep_starts_from_the_instant ... ok

**C50** - `ac` linearizes around the solution of the instant: the closed form of the diode. (HIII-12, AC 50)
Proof: run host | test last_instant::ac_linearizes_a_ramped_diode ... ok

**C51** - `is_static()` is false in each of the four. (HIII-12, AC 51)
Proof: run host | test last_instant::no_analysis_there_is_static ... ok

**C52** - `ac` at the last instant of `tran_rc` agrees with ngspice. (HIII-12, AC 52)
Proof: run parity | test last_instant::ac_at_the_last_instant_of_tran_rc_agrees_with_ngspice ... ok

**C53** - `noise` at the last instant gives `4kT` times the parallel resistance. (HIII-12, AC 53)
Proof: run host | test last_instant::noise_of_a_divider_is_the_closed_form ... ok

**C54** - A continuation after an analysis, or a failed one, gives the bytes of one without it. (HIII-13, AC 54)
Proof: run host | test last_instant::a_continuation_after_it_is_byte_equal ... ok

**C55** - Another analysis is `P0010`, another state `P0012`. (HIII-12, AC 55)
Proof: run host | test last_instant::another_analysis_or_state_is_refused ... ok

**C56** - `set` and `drive` do what the four old calls did, with their codes. (HIII-16, AC 56)
Proof: run host | test actions_at::one_set_and_one_drive_replace_four_calls ... ok

**C57** - The state is one of four, with its instant. (HIII-16, AC 57)
Proof: run host | test sequencing::the_state_follows_the_run ... ok

**C58** - A call the state does not take is `P0012` and changes nothing. (HIII-16, AC 58)
Proof: run host | test sequencing::each_state_refuses_what_it_does_not_take ... ok

**C59** - `run` gives the table of `run_until` with no wait and no stop, for every analysis. (HIII-16, AC 59)
Proof: run host | test sequencing::run_is_run_until_with_nothing ... ok

**C60** - A wait or a stop on another analysis is `P0010`. (HIII-16, AC 60)
Proof: run host | test sequencing::a_wait_on_another_analysis_is_p0010 ... ok

**C61** - Each failure with a code gives it, and the circuit is reached through `advanced`. (HIII-21, AC 61)
Proof: run host | test codes::each_failure_gives_its_code ... ok

**C62** - The rows the sink got are the table. (HIII-17, AC 62)
Proof: run host | test observe::the_sink_gets_the_rows_of_the_table ... ok

**C63** - Progress has the instant, the stop and the count of accepted steps. (HIII-17, AC 63)
Proof: run host | test observe::progress_counts_the_accepted_steps ... ok

**C64** - A cancel suspends the run, and it goes on once the token is reset. (HIII-17, AC 64)
Proof: run host | test observe::a_cancelled_run_is_resumed ... ok

**C65** - A suspended session goes on in another thread. (HIII-19, AC 65)
Proof: run host | test sequencing::a_suspended_session_moves_to_another_thread ... ok

**C66** - A run started with a wait, a stop or a force is not fused, says so, and gives the same table. (HIII-20, AC 66)
Proof: run host | test sequencing::an_interactive_run_is_not_fused ... ok

**C67** - A carrier wait or force in a run started fused is `P0014`. (HIII-20, AC 67)
Proof: run host | test waits::a_carrier_wait_in_a_fused_run_is_p0014 ... ok

**C68** - Python has the same calls and stops at the same bits. (HIII-18, AC 68)
Proof: run py | test_host_iii.py::test_a_crossing_stops_where_the_rust_host_stops PASSED

**C69** - Ctrl-C raises `KeyboardInterrupt` and the run can go on. (HIII-18, AC 69)
Proof: run py | test_host_iii.py::test_an_interrupt_leaves_a_run_that_goes_on PASSED

**C70** - A sink that calls its session gets `HostError`. (HIII-18, AC 70)
Proof: run py | test_host_iii.py::test_a_sink_that_calls_the_session_is_refused PASSED

**C71** - S1 is within every limit of SPEC §10. (HIII-14, AC 71)
Proof: run buck | test startup::the_start_up_is_within_the_limits_of_s1 ... ok

**C72** - The sequence runs on a small design by default. (HIII-14, AC 72)
Proof: run integrated | test mode_sequence::a_small_start_up_is_sequenced_by_the_host ... ok

**C73** - The specification holds the three answers and the codes, and no `await` sketch. (HIII-15, AC 73)
Proof: `grep -q P0014 docs/spec/part_viii_host.md && ! grep -q 'await ' docs/spec/part_viii_host.md && ! grep -rqE '^[|] *G[.]3[345] .*Open' docs/spec`

**C74** - `GAPS.md` lists nothing this feature delivered. (HIII-15, AC 74)
Proof: `! grep -qE '^[|] (H6|H19) [|]' GAPS.md && ! grep -qE 'Left with .host-iii.' GAPS.md`

**C75** - The sequence of the Book prints its output. (HIII-15, AC 75)
Proof: run book | test host::the_sequence_of_the_chapter_prints_its_output ... ok

---

## Handoff

**Dispatched:** nothing yet.
**Next step:** the user answers R1 to R7 of `spec.md` and approves this breakdown; then T1, on the head that holds `spec-closure` and both siblings.
**Book review:** pending (T35).
