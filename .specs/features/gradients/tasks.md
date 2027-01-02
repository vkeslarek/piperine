# Gradients Tasks

## Execution Protocol (MANDATORY - do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the per-task cycle, check_proofs, the Verifier and the gates, with the one change fixed for this feature (below): the contract and the lanes are written without cargo and one lane builds.

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/gradients/design.md`
**Spec**: `.specs/features/gradients/spec.md`
**Status**: Draft, 2026-12-23. It waits for the user's approval of the refined spec and of this breakdown.
**Starts**: after `spec-closure` (with the linear lowering of `origin/sc-g-sites-wip`), `spice-models`, `sweeps-montecarlo-optimization` and phase 1 of `host-analyses` are on `main`. Never at the same time as `host-iii`: both edit the transient protocol.
**Worktree**: `/home/keslarek/Git/piperine-gradients`, branch `feature/gradients`; lanes `/home/keslarek/Git/piperine-gradients-<lane>`, branch `gradients/<lane>`. Every cargo run: `CARGO_TARGET_DIR=/var/tmp/piperine-target-gradients PIPERINE_CACHE_DIR=/var/tmp/piperine-cache-gradients CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, under `nice` and `systemd-run --user --scope -p CPUQuota=300%`; the full gate also `-p MemoryMax=14G -p MemorySwapMax=0`.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run plan**: `cargo test -p piperine-plan --test shape gradient_reads::`
**Run transpile**: `cargo test -p piperine-transpile --test analog param_partials::`
**Run analog**: `cargo test -p piperine-analog-solver --test assembly`
**Run digital**: `cargo test -p piperine-digital-solver --test engine tangents::`
**Run solver-op**: `cargo test -p piperine-solver --test analyses`
**Run solver-transient**: `cargo test -p piperine-solver --test transient gradients::`
**Run session**: `cargo test -p piperine-api --test session gradients::`
**Run api-host**: `cargo test -p piperine-api --test host batch_`
**Run api-lib**: `cargo test -p piperine-api --lib`
**Run cli**: `cargo test -p piperine-cli --test commands`
**Run host-gradients**: `cargo test -p piperine-parity --test source_host gradient`
**Run parity**: `cargo test -p piperine-parity --test parity gradients::`
**Run buck**: `cargo test -p piperine-parity --test buck_closed_loop`
**Run guards**: `cargo test -p piperine-repository-guards --test documentation gradients::`
**Run book**: `cargo test -p piperine --test book`
**Run py**: `rm -f /var/tmp/piperine-gradients-wheels/*.whl && /var/tmp/piperine-python-venv/bin/maturin build --profile dev --manifest-path /home/keslarek/Git/piperine-gradients/crates/piperine-python/Cargo.toml --features python -o /var/tmp/piperine-gradients-wheels && /var/tmp/piperine-python-venv/bin/pip install --force-reinstall --no-deps /var/tmp/piperine-gradients-wheels/*.whl && cd /var/tmp && /var/tmp/piperine-python-venv/bin/pytest -v -p no:cacheprovider --ignore=/home/keslarek/Git/piperine-gradients/crates/piperine-python/tests/test_setup.py /home/keslarek/Git/piperine-gradients/crates/piperine-python/tests`

**41 tasks** (phase 1: 8, phase 2: 26, phase 3: 2, phase 4: 2, phase 5: 3) and 45 checks.

## Execution model

- **Sonnet implements; Opus implements the delicate tasks** (the contract of the solvers, lanes A, B, C, D and F, the merge). Opus verifies, never its own work. After three failed verifications of one task, Opus takes it over. There is no Fable phase.
- **Phase 1 runs no cargo.** What replaces the build is T8, an Opus reading of every signature. The first compile is T35, so the merge lane is Opus's.
- **A lane writes its whole batch and runs no cargo**, one commit per task. Its checks are reading and `check_commit.py`.
- **The full gate runs once**, in T41.
- **Rules every brief carries**: no `git stash`, `reset --hard`, `checkout -- .` or force-push; no `lessons.py`; never kill a process the task did not start, never a parent PID; no new test target; no tolerance outside `ToleranceContract`, none moved; no free function, no macro, no `#[allow]`; full-word names; a doc comment on every item; no `unwrap` or `expect` on a user's path; a form not supported fails by name, and **a tangent nobody computed is an error, never 0**; a file outside the lane's list is not edited.
- **Commits**: conventional type, the trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`, checked with `check_commit.py`.

---

## Test Coverage Matrix

> From `CLAUDE.md` (tests are modules of existing targets; no hand-kept list), `crates/piperine-repository-guards/data/target_plan.tsv` (no new target) and design's "Oracles".

| Code layer | Test type | Expectation | Location | Run |
| ---------- | --------- | ----------- | -------- | --- |
| `GradientReach`, `GradientReads`, plan partials | integration | exact sets; the empty request changes nothing | `crates/piperine-plan/tests/shape/gradient_reads.rs` | `Run plan` |
| Tangent instance of a block | integration, compiled | each partial against the formula's derivative | `crates/piperine-transpile/tests/analog/param_partials.rs` | `Run transpile` |
| Stages, histories, crossings | integration | derivatives written by hand | `crates/piperine-analog-solver/tests/assembly/{stage_tangent,crossing_motion}.rs` | `Run analog` |
| Reactions, queue, definitions | integration | exact tangents; undo; the refusals | `crates/piperine-digital-solver/tests/engine/tangents.rs` | `Run digital` |
| Sensitivities of a run | integration | closed forms, order of convergence, memory | `crates/piperine-solver/tests/transient/gradients.rs`, `tests/analyses/operating_point_gradients.rs` | `Run solver-transient`, `Run solver-op` |
| Host | integration | every criterion, every refusal | `crates/piperine-api/tests/session/gradients.rs` | `Run session` |
| Search | unit, integration | exact optima, the count of candidates | `crates/piperine-api/src/batch/linear_program.rs`, `tests/host/batch_gradient_search.rs` | `Run api-lib`, `Run api-host` |
| Command line, Python | integration | the printed lines; the bound surface | `crates/piperine-cli/tests/commands/gradients.rs`, `crates/piperine-python/tests/test_gradients.py` | `Run cli`, `Run py` |
| Models from source | closed form, finite difference, ngspice | design's oracle table | `crates/piperine-parity/tests/source_host/{gradients,gradient_events}.rs`, `tests/parity/gradients.rs` | `Run host-gradients`, `Run parity`, `Run buck` |
| Documents | guards, listings | the ledgers; each listing runs | `crates/piperine-repository-guards/tests/documentation/gradients.rs`, `tests/book/host.rs` | `Run guards`, `Run book` |

## Gate Check Commands

| Gate | When | Commands |
| ---- | ---- | -------- |
| lane | every task of phases 1 and 2 | none: no cargo. `check_commit.py --message` before each commit |
| phase | T35, T36, T38 to T40 | the Build line, then the `Run` lines the task names |
| full | T41, once | the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace`; the buck stage of that README; `Run py`; `check_proofs.py gradients`; `validate_verification.py gradients` |

---


## Execution Plan

### Phase 1: Contract (one lane, serial, no cargo)

Everything two lanes would both edit. It is read, not built (T8).

```
T1 -> T2
T1 -> T3
T1 -> T4
T2 -> T5
T3 -> T5
T4 -> T5
T5 -> T6
T6 -> T7
T7 -> T8
```

### Phase 2: The lanes (ten, parallel, no cargo)

Each lane starts from T8's head. A lane codes against design's contract; what it calls in another lane is a signature that exists.

```
T9 -> T10
T10 -> T11
T11 -> T12
T13 -> T14
T13 -> T15
T16 -> T17
T17 -> T18
T19 -> T20
T20 -> T21
T19 -> T22
T23 -> T24
T24 -> T25
T26 -> T27
T30 -> T31
T31 -> T32
T33 -> T34
```

Every path is whole; a folder stands for all under it. New files go under the lane's own paths.

| Lane | Tasks | Executor | Files it owns |
| --- | --- | --- | --- |
| A devices | T9 to T12 | Opus | `crates/piperine-plan/`, `crates/piperine-transpile/` |
| B analog | T13 to T15 | Opus | `crates/piperine-analog-solver/` |
| C digital | T16 to T18 | Opus | `crates/piperine-digital-solver/` |
| D solver | T19 to T22 | Opus | `crates/piperine-solver/` |
| E host | T23 to T25 | Sonnet; the seeds of derived params Opus | in `crates/piperine-api/`: `src/{metadata,gradients,record,recorder,table,run_sink,compiled_design,params,outcome,fusion,session}.rs`, `src/gradients/`, `src/session/`, `src/request/rules.rs`, `src/batch/design_cache.rs`, `tests/session/{gradients,fusion,outcome,metadata}.rs` |
| F search | T26 to T27 | Opus | in `crates/piperine-api/`: `src/batch/{linear_program,gradient_search,optimize}.rs`, `tests/host/{batch_gradient_search,batch_optimize}.rs` |
| G cli | T28 | Sonnet | `crates/piperine-cli/`, except the flag table of `src/cli.rs` |
| H python | T29 | Sonnet | `crates/piperine-python/`, both surface tables among them, except `KEYS` of `src/request.rs` |
| I oracles | T30 to T32 | Sonnet | `crates/piperine-parity/tests/`, `tests/e2e/gradients/` |
| J documents | T33 to T34 | Sonnet | `docs/spec/`, `docs/abi/`, `GAPS.md`, `ROADMAP.md`, `crates/piperine-language/tests/support/code_owners.tsv`, `crates/piperine-repository-guards/tests/documentation/gradients.rs` |

**Closed to every lane** (phase 1 finished them; the merge lane alone may change one): `src/{request,lib,batch,verdict}.rs` and `src/request/{overrides,run_table}.rs` of `piperine-api`, `crates/piperine-parity/src/contract.rs`, the `main.rs` of every test target, `crates/piperine-repository-guards/data/dictionary.txt`, `design.md` and this file.

- A word a guard's dictionary has not is **listed in the lane's hand back**, and the merge lane adds them all; so are the ticks of this file. Otherwise ten lanes meet there.
- What a lane needs from another is a signature of design's contract, which exists and fails by name. Lane E alone calls three others (A: `GradientReach`, `GradientReads`; D: `GradientRequest`, `GradientView`, `record_gradient`).
- The derived params (`GradientParam.moves`) are lane E's: a difference over `Params::changes`, in `src/gradients/seeds.rs`.

No two lanes edit one file. Two lanes edit one crate only in `piperine-api` (E and F), by the files above. A lane that needs another's file stops and reports.

### Phase 3: Merge and build (one lane)

The first cargo run of the feature.

```
T35 -> T36
```

### Phase 4: The Book (one lane)

The listings are held to the built binary. It ends with the user's Book review.

```
T37 -> T38
```

### Phase 5: Verification and close

Opus verifies; the full gate runs once.

```
T39 -> T41
T40 -> T41
```

## Task Breakdown

### Phase 1: Contract (one lane, serial, no cargo)

#### T1: The census of the tree of the day

**What**: Write `baseline.md` by reading alone: (1) the head and that it holds `spec-closure` with the linear lowering, the sibling plans' phases, and whether `host-iii` is merged; (2) that `terms_block` is generic over `RuntimeReal` and `terms` passes params as `RealDual::constant` (design, R2): **if not, stop and report**; (3) the file of each owner in design's table and any name that moved; (4) every caller that lists `PlanMode`, `Sink` or `RunSpec` exhaustively; (5) the source of a two-instance design where a param is read only through a derived one, and the path by which `ParamStampCollector` gives it no stamp; (6) the bytes to compare in GRD-11: the generated source and the output of the runs T7 names.

**Where**: `.specs/features/gradients/baseline.md`
**Also touches**: nothing
**Depends on**: None
**Requirement**: GRD-11, GRD-17
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [x] six sections, each with the command that produced it
- [x] the stop condition of (2) is answered in the first line

**Tests**: review: every section names its command; read by T8
**Gate**: none: no cargo in phase 1; compiled in T35

**Commit**: `docs(specs): the census of main before gradients`

---

#### T2: Contract: the plan and the transpiler

**What**: Add `gradient.rs` with `GradientObstacle`, `GradientReach`, `GradientReads`, `BodyGradientReads` as design writes them; `of` returns the empty set until T9. Add `Transpiler::differentiated`; `Transpiler::new` passes the empty set.

**Where**: `crates/piperine-plan/src/gradient.rs`
**Also touches**: `crates/piperine-plan/src/lib.rs`, `crates/piperine-transpile/src/transpiler.rs`
**Depends on**: T1
**Requirement**: GRD-01, GRD-04
**Lane**: contract
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [x] the signatures are design's, letter for letter
- [x] no caller of `Transpiler::new` changes

**Tests**: the existing suites, unmoved
**Gate**: none: no cargo in phase 1; compiled in T35

**Commit**: `feat(plan): the types of a gradient request`

---

#### T3: Contract: the analog tangents

**What**: Add `tangent.rs`, `history_tangent.rs`, `crossing_motion.rs` with design's types and `Assembly` methods; move `SensitivityEngine` here and re-export it from the solver. A body not written yet returns `AnalogError` naming its task, never zeros.

**Where**: `crates/piperine-analog-solver/src/device/tangent.rs`
**Also touches**: `crates/piperine-analog-solver/src/device/{history_tangent,crossing_motion}.rs`, `src/device.rs`, `src/lib.rs`, `crates/piperine-solver/src/analyses/sensitivity.rs` (the re-export)
**Depends on**: T1
**Requirement**: GRD-06, GRD-07
**Lane**: contract
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [x] the signatures are design's
- [x] each unwritten body fails by name

**Tests**: the existing suites, unmoved
**Gate**: none: no cargo in phase 1; compiled in T35

**Commit**: `feat(analog): the types of a step's tangent`

---

#### T4: Contract: the digital tangents

**What**: Add `tangent.rs` with `Tangent`, `CarrierTangents`, `RecordTangent`, `SampleTangents`, `TangentCause`, and `tangent/reaction.rs` with `ReactionDifference`; `EngineDigital::carry_tangents` holds an `Option` that is `None` in every run of today.

**Where**: `crates/piperine-digital-solver/src/tangent.rs`
**Also touches**: `crates/piperine-digital-solver/src/tangent/reaction.rs`, `src/engine.rs`, `src/lib.rs`
**Depends on**: T1
**Requirement**: GRD-09
**Lane**: contract
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [x] the signatures are design's
- [x] with `None` no branch is added inside the reaction loop but one test per microstep

**Tests**: the existing suites, unmoved
**Gate**: none: no cargo in phase 1; compiled in T35

**Commit**: `feat(digital): the types of a carrier's tangent`

---

#### T5: Contract: the solver's request and view

**What**: Add `analyses/gradient.rs` with `GradientRequest`, `MissingGradient`, `GradientView`, `ForwardSensitivity`; `StepView::gradients` (`None`); `Sink::record_gradient` with an empty default; `protocol/transient/motion.rs` with `EventMotion`; the `Option<GradientRequest>` on the entry points of `op`, `dc` and `transient`.

**Where**: `crates/piperine-solver/src/analyses/gradient.rs`
**Also touches**: `crates/piperine-solver/src/protocol/{step,sink}.rs`, `src/protocol/transient/motion.rs`, `src/protocol/transient.rs`, `src/analyses/transient/options.rs`, `src/prelude.rs`
**Depends on**: T2, T3, T4
**Requirement**: GRD-06, GRD-12
**Lane**: contract
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [x] the signatures are design's
- [x] a request in a run before T19 fails by name

**Tests**: the existing suites, unmoved
**Gate**: none: no cargo in phase 1; compiled in T35

**Commit**: `feat(solver): the request and the view of a run's gradients`

---

#### T6: Contract: the host's request and result

**What**: Add `gradients.rs` with `Gradients`, `GradientEntry`, `NoGradient`, `GradientAvailability`, `NoGradientReason`; `RunSpec::{gradients,exclude_gradients}` and their two keys in the key tables; `ParamInfo::gradient`; `RunOutcome::gradients`; `DesignStructure::gradients`; the flags `--gradients` and `--exclude-gradients` and the two Python keywords as rows; `Method::Gradient`'s branch calls `GradientSearch`, which refuses by name until T27.

**Where**: `crates/piperine-api/src/gradients.rs`
**Also touches**: `crates/piperine-api/src/{request,metadata,outcome,lib,session}.rs`, `src/request/{overrides,run_table}.rs`, `src/batch/{design_cache,gradient_search,linear_program,optimize}.rs`, `crates/piperine-cli/src/cli.rs`, `crates/piperine-python/src/request.rs`, `crates/piperine-python/python/piperine/session.py`
**Depends on**: T5
**Requirement**: GRD-02, GRD-03, GRD-12, GRD-15
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [x] every type and field is the approved API's (B5)
- [x] after this task no lane edits `request.rs`, `session.rs`, `cli.rs`'s flag table or the keyword list, except the owner the lane table names

**Tests**: the existing suites, unmoved; the key-table tests gain the two rows
**Gate**: none: no cargo in phase 1; compiled in T35

**Commit**: `feat(api): the request and the result of gradients`

---

#### T7: Contract: tolerance, fixtures, test modules

**What**: Add `ToleranceContract::GRADIENT` (relative 1e-4, absolute 0) with design's rationale; the fixtures `gradient_{divider,derived,edge,rc,sample,timer,last_accepted,parabola,swap,buck}.msl`, each a model of design's oracle table with its closed form in the header; every new test module of the coverage matrix as a file with its `//!` header and its `mod` line.

**Where**: `crates/piperine-parity/src/contract.rs`
**Also touches**: `tests/e2e/gradients/src/gradient_*.msl`, the `main.rs` of the test targets in the coverage matrix, the new empty modules
**Depends on**: T6
**Requirement**: GRD-13
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [x] no existing constant moves
- [x] each fixture header states its closed form and the numbers of `reference/saltation.py` where they apply
- [x] the event fixtures set `max_step` to the stop time over 200 or finer in their run tables

**Tests**: the existing suites, unmoved of its own: a fixture is tested by the lanes
**Gate**: none: no cargo in phase 1; compiled in T35

**Commit**: `test: the contract and the fixtures of gradients`

---

#### T8: Read the contract against the tree

**What**: An Opus that wrote none of T2 to T7 reads every signature against its callers and imports (ownership, `Send`, visibility, the crate arrows, exhaustive matches from the census) and fixes what would not compile. No cargo: this is what stands in for it.

**Where**: `.specs/features/gradients/design.md`
**Also touches**: the files of T2 to T7
**Depends on**: T7
**Requirement**: GRD-11
**Lane**: contract
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [x] design's contract block equals the code
- [x] the crate arrows are unchanged
- [x] each fix is listed in the commit body

**Tests**: review: the reading itself
**Gate**: none: no cargo in phase 1; compiled in T35

**Commit**: `docs(specs): the contract of gradients, read against the tree`

---

### Phase 2: The lanes (ten, parallel, no cargo)

#### T9: Which params have a gradient

**What**: `GradientReach::of` over `Dependencies` and `DerivePlan`: a param reaches a gradient when it, or a param derived from it, is read by the value of a contribution, a probe-reading expression, a commit of a float, or an event's expression or time. Otherwise the reason. `GradientReads::of` closes a request over derived params and gives **every body of the design** the `f64` carriers and the time its `terms`, limit inputs or `cross` read.

**Where**: `crates/piperine-plan/src/gradient.rs`
**Also touches**: `crates/piperine-plan/tests/shape/gradient_reads.rs`
**Depends on**: T8
**Requirement**: GRD-01
**Lane**: A devices
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] with a request, a sine source no param reaches has `time`, and a body that reads a real carrier has it
- [ ] a condition alone gives `Selects`; a value that ends only in non-floats `DiscreteOnly`
- [ ] a param read only by an `after` has a gradient
- [ ] a param of no `gradients` request leaves every body's reads empty
- [ ] C1: `gradient_reads::a_param_that_reaches_a_contribution_a_probe_or_an_event_has_a_gradient` passes (`run plan`)
- [ ] C2: `gradient_reads::a_selecting_param_and_a_discrete_only_param_have_none` passes (`run plan`)

**Tests**: five modules of one instance each, exact sets
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(plan): which params have a gradient`

---

#### T10: Partials against the requested reads

**What**: `BodyPlan` takes the body's `BodyGradientReads` and declares, in `terms`, the limits' inputs and `cross`, one partial per write and requested read that flows into it; the reads and slots of a plan with an empty request are unchanged.

**Where**: `crates/piperine-plan/src/plan.rs`
**Also touches**: `src/plan/builder.rs`, `src/prepared.rs`, `src/prepared/constancy.rs`, `src/digital/events.rs`, `tests/shape/gradient_reads.rs`
**Depends on**: T9
**Requirement**: GRD-04, GRD-11
**Lane**: A devices
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] every param in `BodyGradientReads.params`, derived ones included, is not constant for `PreparedValues`; a prepared function that reads one is refused by name
- [ ] a wanted read that reaches a written value through a cast to `f16`, `f32` or `f128` is refused by name; one to an integer, a logic value or a condition declares nothing
- [ ] `BodyPlan::build(body)` keeps its signature, and the reads come through a second constructor: tests of other lanes call it
- [ ] with an empty request the plans of every body of the existing suites are equal to today's
- [ ] a kernel function of a convolution declares none (ABI §7.3)

**Tests**: the plan of a resistor with `r` requested: the exact partial list; the same body with none: equal to today's
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(plan): declare partials against the requested params`

---

#### T11: The tangent instance of the block

**What**: `ReadTangent`: for each wanted partial against a requested read, `terms` calls `terms_block::<RealDual<1>>` with that read seeded. A param in the body's reads, derived or asked, is not constant for `PreparedValues`, so what reads it is in the block (design D20); a requested real carrier is an `R`; a composite param is lifted by float leaf.

**Where**: `crates/piperine-transpile/src/print/analog/read_tangent.rs`
**Also touches**: `src/print/analog.rs`, `src/print/analog/{limit,chunks}.rs`, `src/print/prepared.rs`, `src/transpiler.rs`, `tests/analog/param_partials.rs`
**Depends on**: T10
**Requirement**: GRD-04, GRD-05, GRD-11
**Lane**: A devices
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] the block's lines are printed once
- [ ] the code that writes the values is the same text
- [ ] each partial of diode, MOS level 1, a switch branch and a chunked block agrees with a central difference of the compiled function
- [ ] C30: `param_partials::no_request_generates_the_source_of_today` passes (`run transpile`)

**Tests**: compiled bodies, compared with the closed derivative of the model's formula
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(transpile): partials against params by one instance of the block`

---

#### T12: The same for crossings

**What**: `cross<k>` writes partials against requested params, real carriers and `TIME` through the same `ReadTangent`.

**Where**: `crates/piperine-transpile/src/print/digital/cross.rs`
**Also touches**: `tests/analog/param_partials.rs`
**Depends on**: T11
**Requirement**: GRD-07
**Lane**: A devices
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] `v(a) - vth - k * now()` gives -1 for `vth` and -k for `TIME`
- [ ] no second printer of a tangent exists

**Tests**: the two exact values
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(transpile): a crossing's partials against params and time`

---

#### T13: The tangent of a stage

**What**: `stage_tangent`: the right side from the declared partials seeded by `ReadTangents`, and the companion of each charge differentiated in its coefficients by `StepMotion`, for the trapezoidal, BDF2, restarted and jump stages. An undeclared param is differenced once at the accepted values and the engine says so.

**Where**: `crates/piperine-analog-solver/src/device/tangent.rs`
**Also touches**: `src/device/{ddt,assembly}.rs`, `tests/assembly/stage_tangent.rs`
**Depends on**: T8
**Requirement**: GRD-06
**Lane**: B analog
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] a read that moves and has no declared partial is differenced along its motion or is an error that names it
- [ ] an operating-point variable is the central difference of its function along the point's tangent
- [ ] `rate_right_side`: three rounds on a backward-Euler stage give `f − z³·f/(1+z)³` for `x' = f = −a·x`, `z = a·h`
- [ ] one stage of an RC in each of the four forms equals the derivative written by hand in the test, to `FUNCTION_GRID`
- [ ] a moving end alone (`params` all 0) gives the time direction

**Tests**: four stages, exact expressions
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(analog): differentiate a stage as it was computed`

---

#### T14: The tangents of the histories

**What**: `HistoryTangents` for charges and their currents, delays (whose reading time moves with the point and with `td`), convolutions (the kernel differenced once), and `LAST_ACCEPTED` (the tangent of the value kept at the previous accepted point); cloned by a mark, restored with it.

**Where**: `crates/piperine-analog-solver/src/device/history_tangent.rs`
**Also touches**: `src/device/{delay,convolution}.rs`, `src/terms/last_accepted.rs`, `tests/assembly/stage_tangent.rs`
**Depends on**: T13
**Requirement**: GRD-06, GRD-16
**Lane**: B analog
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] after a backward-Euler step whose end moved, the charge is that of `kept` and the current that of `computed`
- [ ] the slope of the interpolant enters a delay whose `td` is the param
- [ ] samples dropped by compaction drop their tangents
- [ ] C44: `stage_tangent::each_stage_is_differentiated_as_computed` passes (`run analog`)

**Tests**: a delayed ramp `k·(t − td)`: exact for `k` and for `td`; `last_accepted` of a ramp: `t` of the previous point
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(analog): carry the tangents of the integrator's histories`

---

#### T15: The motion of a crossing

**What**: `crossing_motion`: value, fixed part, slope and curvature of a watched expression from its partials, `a` and `b`; `time_tangent`, `grazes`, `extremum_within`.

**Where**: `crates/piperine-analog-solver/src/device/crossing_motion.rs`
**Also touches**: `src/device/watch.rs`, `tests/assembly/crossing_motion.rs`
**Depends on**: T13
**Requirement**: GRD-07, GRD-10
**Lane**: B analog
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] the three rules are design's, with no other constant

**Tests**: a parabola on both sides of `sqrt(eps/a) = ttol`, and of the 1e-6 reach
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(analog): how a crossing moves with a param`

---

#### T16: Tangents of carriers and pending commits

**What**: `CarrierTangents`: one value per param and float leaf, one per pending commit's leaves and one for its due time, kept beside the queue by its order number, undone by the journal's marks and dropped with a cancelled commit.

**Where**: `crates/piperine-digital-solver/src/tangent.rs`
**Also touches**: `src/{queue,journal,store}.rs`, `src/engine/{instant,advance}.rs`, `tests/engine/tangents.rs`
**Depends on**: T8
**Requirement**: GRD-08, GRD-09
**Lane**: C digital
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] a commit replaced by `REPLACE` leaves no tangent
- [ ] after a restore every tangent equals its value before the mark

**Tests**: apply, cancel, restore: exact values
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(digital): the tangents a carrier and the queue hold`

---

#### T17: The difference of a reaction

**What**: `ReactionDifference` as design writes it: two more calls at `δ = 1e-6`, compared pair by pair, once more at `δ/100` when the lists differ, else the cause `CommitsChange`. Only reactions a tangent reaches. Records and `after` times included. An `IRREVERSIBLE` reaction is not called again: what it writes from what moves is missing with `P0010` (PARA REVISAO; was: refused when its instance is bound).

**Where**: `crates/piperine-digital-solver/src/tangent/reaction.rs`
**Also touches**: `src/run.rs` (`call_reaction`), `tests/engine/tangents.rs`
**Depends on**: T16
**Requirement**: GRD-08, GRD-09, GRD-10
**Lane**: C digital
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] the step is `δ` of the owner's scale
- [ ] the extra calls reach no queue, observer or log
- [ ] `q <- x * p after d` gives the tangents of the value and of the due time to 1e-8 relative of the written derivative
- [ ] a commit whose count changes with `p` is missing and names the reaction
- [ ] C18: `tangents::a_commit_that_is_not_real_sets_none` passes (`run digital`)
- [ ] C28: `tangents::an_irreversible_reaction_is_refused_by_name` passes (`run digital`)

**Tests**: those three, with the calls counted
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(digital): differentiate a reaction by its own difference`

---

#### T18: Definitions, resolvers, and what is missing

**What**: The same difference over real definitions and real resolvers in the tangent's cone, in the walk's order; `Missing` crosses a difference only when the value it stands for moves the result.

**Where**: `crates/piperine-digital-solver/src/tangent.rs`
**Also touches**: `src/run.rs` (`land`), `tests/engine/tangents.rs`
**Depends on**: T17
**Requirement**: GRD-09, GRD-10
**Lane**: C digital
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] two commits due at one instant with different motions are `Missing(OrderChanges)`
- [ ] a cycle that relaxes is differenced at its settled value
- [ ] an integer definition ends the tangent
- [ ] C19: `definition_tangents::a_logic_carrier_gives_none_to_its_reader_and_a_real_in_an_option_is_refused` passes (`run digital`)

**Tests**: `sum` of two real drives: the sum of the two tangents; a missing input times 0 is not missing
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(digital): carry tangents through definitions and resolvers`

---

#### T19: The step's sensitivities

**What**: `ForwardSensitivity`: after a step is accepted, assemble and factor each stage at its solution (symbolic part reused), solve each param and, at an event, the time direction; keep `D`, `τ` and the histories; put them in `DeviceMark` and `TransientCheckpoint`; return to them on a revoked, retaken or zero-width step. `ẋ` by three rounds in a step that holds a backward-Euler stage; the scale of a param that is 0.

**Where**: `crates/piperine-solver/src/analyses/gradient.rs`
**Also touches**: `src/analyses/transient/{attempt,system}.rs`, `src/protocol/{sides,transient}.rs`, `tests/transient/gradients.rs`
**Depends on**: T8
**Requirement**: GRD-06, GRD-11
**Lane**: D solver
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] the row after a jump, and the rows after a timer inside that step, are those of `reference/rate.py`
- [ ] nothing the solver reads is written
- [ ] one factorization per stage whatever the number of params, counted
- [ ] the memory of 1e5 steps equals that of 1e3
- [ ] C12: `gradients::an_rc_charge_follows_its_closed_form` passes (`run solver-transient`)
- [ ] C23: `gradients::the_memory_of_a_long_run_is_that_of_a_short_one` passes (`run solver-transient`)

**Tests**: an RC charge against its closed form; the count; a retaken step
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(solver): integrate the sensitivities of a transient`

---

#### T20: Where a step ends

**What**: `EventMotion`: the rows of design's table, a missing motion as a fixed end, the fixed-time view `D - x'τ`, instants with several causes, and the two diagnostics of the analog side.

**Where**: `crates/piperine-solver/src/protocol/transient/motion.rs`
**Also touches**: `src/protocol/transient.rs`, `src/protocol/transient/retake.rs`, `tests/transient/gradients.rs`
**Depends on**: T19
**Requirement**: GRD-07, GRD-08, GRD-10
**Lane**: D solver
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] no formula named saltation in the code: the correction follows from the step
- [ ] two causes with different motions at one instant are `EventAppears`
- [ ] C14: `gradients::a_source_dropped_at_the_crossing_carries_the_saltation` passes (`run solver-transient`)

**Tests**: the dropped source of `reference/saltation.py` at T/50, T/100, T/200: the error falls by at least 3 at each halving
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(solver): the ends of a step move with their events`

---

#### T21: What is missing, block by block

**What**: The connected blocks of the Jacobian; a missing carrier or event time makes missing the unknowns of its block; the table from cause index to `MissingGradient`; `GradientView` and `record_gradient`.

**Where**: `crates/piperine-solver/src/analyses/gradient/missing.rs`
**Also touches**: `src/analyses/gradient.rs`, `src/protocol/sink.rs`, `tests/transient/gradients.rs`
**Depends on**: T20
**Requirement**: GRD-10, GRD-12
**Lane**: D solver
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] the message names the instance and the time as the user wrote them
- [ ] C27: `gradients::a_crossing_that_grazes_has_no_derivative_by_what_moves_it` passes (`run solver-transient`)

**Tests**: two circuits in one design, one grazing: its records are `E0807`, the other's are numbers
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(solver): name what has no gradient and keep the rest`

---

#### T22: The operating point

**What**: The adjoint over the tangent cone when no reaction wrote a real carrier, else the forward rounds; every point of `dc`; the first point of a transient, `UIC` included; `ParamStampCollector` seeds every reader of a derived param.

**Where**: `crates/piperine-solver/src/analyses/adjoint.rs`
**Also touches**: `src/analyses/{sensitivity,dc}.rs`, `src/protocol/transient/operating_point.rs`, `tests/analyses/operating_point_gradients.rs`
**Depends on**: T19
**Requirement**: GRD-04, GRD-05, GRD-17
**Lane**: D solver
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] one transpose solve per output, counted, with 1 and with 8 params
- [ ] the design of the census's section 5 gives the chain rule, and gave 0 before
- [ ] C8: `operating_point_gradients::eight_params_take_one_transposed_solve_for_each_unknown` passes (`run solver-op`)
- [ ] C11: `operating_point_gradients::a_param_read_only_through_a_derived_param_is_not_zero` passes (`run solver-op`)

**Tests**: the divider, the derived param, a real carrier written at the operating point: closed forms
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(solver): gradients at an operating point, through derived params`

---

#### T23: Metadata and exclusions

**What**: `ParamInfo::gradient` from `GradientReach`; `exclude_gradients` gives `Excluded`; a path that names no param is `E0801`; a request for a param with none is `E0809` with the reason in words.

**Where**: `crates/piperine-api/src/metadata.rs`
**Also touches**: `src/gradients.rs`, `src/request/rules.rs`, `tests/session/gradients.rs`
**Depends on**: T8
**Requirement**: GRD-02, GRD-03, GRD-10
**Lane**: E host
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the refusal comes before anything compiles
- [ ] a foreign instance is named in its refusal
- [ ] C3: `gradients::each_param_says_whether_it_has_a_gradient_and_why_not` passes (`run session`)
- [ ] C5: `gradients::an_excluded_param_has_no_gradient` passes (`run session`)
- [ ] C6: `gradients::an_exclusion_that_names_no_param_is_e0801` passes (`run session`)
- [ ] C26: `gradients::a_param_with_no_gradient_is_e0809_with_its_reason` passes (`run session`)

**Tests**: one param per reason; the texts
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(api): the gradient of a param in the metadata`

---

#### T24: Run with gradients

**What**: The runners of `op`, `dc` and `transient` build with `GradientReads` and `FusionChoice::Members`, pass the request, and refuse the seven other analyses with `P0010`. `DesignStructure` carries the set.

**Where**: `crates/piperine-api/src/session/run.rs`
**Also touches**: `src/session.rs`, `src/{compiled_design,fusion}.rs`, `src/gradients/seeds.rs`, `src/session/{operating_point,sweep,transient,last_instant,live}.rs`, `src/batch/design_cache.rs`, `tests/session/gradients.rs`
**Depends on**: T23
**Requirement**: GRD-04, GRD-06, GRD-11, GRD-12
**Lane**: E host
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] a nonzero entry of `moves` that is not in the reads of its body is an error by name before the run
- [ ] `Session::open_until` refuses or builds with the request as `open` does
- [ ] a run with no key builds what it builds today, by the cache key
- [ ] C34: `gradients::an_analysis_with_no_gradient_is_refused_by_name` passes (`run session`)

**Tests**: the refusal per analysis; the unchanged key
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(api): run an analysis with gradients`

---

#### T25: Entries and columns

**What**: The recorder fills `Gradients::entries` from `record_gradient` and the columns `d(<signal>)/d(<param>)` from `StepView::gradients`; a missing value prints its code; a `None` field has no entry.

**Where**: `crates/piperine-api/src/gradients.rs`
**Also touches**: `src/record.rs`, `src/recorder.rs`, `src/table.rs`, `tests/session/gradients.rs`
**Depends on**: T24
**Requirement**: GRD-06, GRD-12
**Lane**: E host
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `entries` are in the order of the run's records, then of the fields, then of the key: a test with a target written twice and by two instances pairs each margin with its slope by position
- [ ] a real field of a `trace` is `NotCarried`, never 0 and never left out
- [ ] the rows are those of the run without the key
- [ ] a CSV holds the columns
- [ ] C31: `gradients::an_entry_per_record_field_and_param` passes (`run session`)
- [ ] C33: `gradients::a_transient_gains_columns_and_no_rows` passes (`run session`)

**Tests**: entry by entry on the divider; the header of a transient
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(api): the gradients of a run's records and rows`

---

#### T26: A small dense linear program

**What**: `LinearProgram::solve`: bounded simplex with Bland's rule, `None` when infeasible.

**Where**: `crates/piperine-api/src/batch/linear_program.rs`
**Also touches**: nothing
**Depends on**: T8
**Requirement**: GRD-15
**Lane**: F search
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] no dependency is added
- [ ] Bland's rule on the cycling example of Beale ends
- [ ] C45: `batch::linear_program::tests::five_programs_by_hand` passes (`run api-lib`)

**Tests**: unit: three programs solved by hand, one infeasible, Beale's
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(api): a linear program for the gradient search`

---

#### T27: The gradient search

**What**: `GradientSearch::run` as design writes it, `Optimize::run` calling it for `Method::Gradient`, its refusals first; the test that held the old refusal becomes the test of the method.

**Where**: `crates/piperine-api/src/batch/gradient_search.rs`
**Also touches**: `src/batch/optimize.rs`, `tests/host/{batch_gradient_search,batch_optimize}.rs`
**Depends on**: T26
**Requirement**: GRD-15
**Lane**: F search
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] the entries of `checks` are paired with the run's `checks` records by position; a count or an instance that differs is an error
- [ ] the box, the ranks and the end rule are SMO's, by its types
- [ ] a missing gradient halves the region and ends with its code at the convergence size
- [ ] with `worst`, two crossing objectives end at their corner
- [ ] C36: `batch_gradient_search::two_objectives_end_at_their_corner` passes (`run api-host`)
- [ ] C37: `batch_gradient_search::size_rc_in_at_most_forty_candidates` passes (`run api-host`)
- [ ] C38: `batch_gradient_search::a_vary_param_with_no_gradient_is_e0809` passes (`run api-host`)
- [ ] C39: `batch_gradient_search::a_yield_has_no_gradient` passes (`run api-host`)
- [ ] C40: `batch_gradient_search::a_missing_gradient_halves_the_region` passes (`run api-host`)

**Tests**: a quadratic and a two-line corner with exact optima; `batch_size_rc.msl`
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(api): search with gradients`

---

#### T28: Flags, tables and `info`

**What**: `--gradients`, `--exclude-gradients`; after the table one gradient table `record`, `field`, `param`, `value`; the column `gradient` of `piperine info`.

**Where**: `crates/piperine-cli/src/render/gradients.rs`
**Also touches**: `src/commands/{run,info}.rs`, `src/render.rs`, `tests/commands/gradients.rs`
**Depends on**: T8
**Requirement**: GRD-02, GRD-12
**Lane**: G cli
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] a diagnostic stands in the column `value` with its code and its event
- [ ] no rule of what is printed lives outside `piperine-api` but the layout
- [ ] C4: `gradients::info_lists_the_gradient_of_each_param` passes (`run cli`)
- [ ] C32: `gradients::the_gradient_table_follows_the_run` passes (`run cli`)

**Tests**: the output of `gradient_edge`, line by line
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(cli): print the gradients of a run`

---

#### T29: The Python host

**What**: `session.outcome.gradients`, `Gradient`, `NoGradient(code=...)`, `ParamInfo.gradient`, the two keywords, `method="gradient"`; the rows of the two surface tables.

**Where**: `crates/piperine-python/src/gradients.rs`
**Also touches**: `src/{lib,metadata,session}.rs`, `python/piperine/{__init__.py,session.py,metadata.py,_piperine.pyi}`, `tests/{host_surface,api_cases}.tsv`, `tests/test_gradients.py`
**Depends on**: T8
**Requirement**: GRD-12
**Lane**: H python
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every new public item of the API is bound or an exception with its reason
- [ ] C35: `test_gradients.py::test_the_outcome_holds_numbers_and_no_gradient` passes (`run py`)

**Tests**: the divider's value, the code of a grazing edge, one refusal
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `feat(python): gradients in the outcome of a session`

---

#### T30: The finite-difference oracle

**What**: A test type that runs a design at `p(1 ± Δ)` and `p(1 ± Δ/2)`, gives the estimate and its bound (design, Oracles), and fails as an oracle when the bound is above a tenth of `GRADIENT`.

**Where**: `crates/piperine-parity/tests/source_host/gradients.rs`
**Also touches**: nothing
**Depends on**: T8
**Requirement**: GRD-13
**Lane**: I oracles
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] it reads run results only
- [ ] its own test: a quadratic response whose difference is exact, and one whose bound is too large and fails

**Tests**: those two
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `test(parity): a finite difference that knows its error`

---

#### T31: Gradients against closed forms

**What**: Every row of design's oracle table on its fixture through a `Session`, and `gradient_buck.msl` under the finite difference.

**Where**: `crates/piperine-parity/tests/source_host/gradients.rs`
**Also touches**: `tests/source_host/gradient_events.rs`
**Depends on**: T30
**Requirement**: GRD-04 to GRD-10, GRD-13, GRD-16
**Lane**: I oracles
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] no expected value comes from the code under test
- [ ] a step after a jump that lands on another event has its case, a timer at a fixed time among them, at T/400 or finer (design, "The rate of a solution"); the row right after a jump is compared like any other
- [ ] C7: `gradients::each_point_of_a_sweep_has_its_gradients` passes (`run host-gradients`)
- [ ] C9: `gradients::the_ratio_of_a_divider_by_the_chain_rule` passes (`run host-gradients`)
- [ ] C13: `gradient_events::the_edge_of_a_ramp_moves_by_one_over_its_slope` passes (`run host-gradients`)
- [ ] C15: `gradient_events::two_events_of_one_instant_apply_in_microstep_order` passes (`run host-gradients`)
- [ ] C16: `gradient_events::a_timer_and_a_delay_move_by_their_own_derivative` passes (`run host-gradients`)
- [ ] C17: `gradient_events::a_sample_at_a_moving_instant` passes (`run host-gradients`)
- [ ] C20: `gradient_events::a_run_that_crosses_events_agrees_with_the_finite_difference` passes (`run host-gradients`)
- [ ] C21: `gradients::a_closed_loop_buck_agrees_with_the_finite_difference` passes (`run host-gradients`)
- [ ] C22: `gradients::last_accepted_has_the_sensitivity_of_the_point_before` passes (`run host-gradients`)
- [ ] C24: `gradient_events::a_crossing_within_ttol_of_its_extremum_is_e0807` passes (`run host-gradients`)
- [ ] C25: `gradient_events::an_event_about_to_appear_or_to_swap_is_e0808` passes (`run host-gradients`)

**Tests**: one test per row
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `test(parity): gradients against closed forms`

---

#### T32: Parity with `.sens`, and the bytes

**What**: `sens_divider` with `gradients` against ngspice's `.sens`; the 50 µs run of `examples/buck` with and without the key, compared byte by byte, in the target `buck_closed_loop`.

**Where**: `crates/piperine-parity/tests/parity/gradients.rs`
**Also touches**: `crates/piperine-parity/tests/buck_closed_loop.rs`
**Depends on**: T31
**Requirement**: GRD-11, GRD-13
**Lane**: I oracles
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the buck's comparison covers rows, records and event times
- [ ] C10: `gradients::sens_divider_agrees_with_ngspice` passes (`run parity`)
- [ ] C29: `the_buck_with_gradients_prints_the_same_bytes` passes (`run buck`)

**Tests**: three derivatives under `SENSITIVITY`; one equality of bytes
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `test(parity): gradients against ngspice, and a run that does not move`

---

#### T33: The specification

**What**: §23.2 and §23.3: the wording of `E0807` and `E0808` (R3, R4), that the step after an event takes its motion up whole, so 4e holds as written; §21 rule 10: `exclude_gradients`; ABI §6.1.2 rule 5: the sensitivity of a `LAST_ACCEPTED` term along a trajectory is that of its value at the previous accepted solution; ABI §7.2: which partials a build declares.

**Where**: `docs/spec/part_viii_host.md`
**Also touches**: `docs/spec/part_vi_io.md`, `docs/abi/part_ii_tables.md`, the ABI's §7.2 and its Annex D
**Depends on**: T8
**Requirement**: GRD-14, GRD-16
**Lane**: J documents
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] §23.3's rules keep their numbers
- [ ] each sentence is one the tests hold

**Tests**: the structure guards of the spec and of the ABI
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `docs(spec): gradients as they are computed`

---

#### T34: The ledgers

**What**: `GAPS.md` loses H8, the row `method = "gradient"` and the three codes; `code_owners.tsv` loses three rows; `ROADMAP.md` says forward for a transient and drops what this feature delivered; GAPS gains ABI lanes (owner ABI 1.1) and foreign instances (owner `foreign-models`).

**Where**: `GAPS.md`
**Also touches**: `ROADMAP.md`, `crates/piperine-language/tests/support/code_owners.tsv`, `crates/piperine-repository-guards/tests/documentation/gradients.rs`
**Depends on**: T33
**Requirement**: GRD-14
**Lane**: J documents
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the guard that held the refused method now holds that no row names it
- [ ] C42: `gradients::gaps_lists_no_gradient_row` passes (`run guards`)
- [ ] C43: `gradients::the_abi_says_how_a_last_accepted_term_is_differentiated` passes (`run guards`)

**Tests**: the guard module
**Gate**: none in the lane (no cargo); built and run in T35

**Commit**: `docs: close h8`

---

### Phase 3: Merge and build (one lane)

#### T35: Merge and build

**What**: Merge the ten lanes in the order A, B, C, D, E, F, G, H, I, J; build; run each `Run` line once; send each failure to its lane's owner. A signature that changed is changed in design too.

**Where**: `.specs/features/gradients/tasks.md`
**Also touches**: the fixes
**Depends on**: T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25, T26, T27, T28, T29, T30, T31, T32, T33, T34
**Requirement**: every requirement
**Lane**: merge
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] the Build line is green with no warning
- [ ] every `Run` line but `book` passes
- [ ] an assertion changes only when its closed form was wrong, and the commit shows the algebra

**Tests**: every target of the lanes
**Gate**: Build; every `Run` line but `book`

**Commit**: `docs(specs): merge the lanes of gradients`

---

#### T36: What it costs

**What**: Measure on `gradient_buck.msl`, `examples/buck` and one MOS model of `std/spice`: `rustc` time and source bytes with 0, 1 and 8 params; run time per param; peak memory at two stop times. Write the table in design.

**Where**: `.specs/features/gradients/design.md`
**Also touches**: nothing
**Depends on**: T35
**Requirement**: GRD-06, GRD-11
**Lane**: merge
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `rustc` time is at most 1.6 times that of the same design without the key, or the overrun is reported with its cause
- [ ] peak memory does not grow with the stop time
- [ ] with no key the generated source of every design equals the census's bytes

**Tests**: the census's bytes, compared
**Gate**: Build; the measurements, each alone on the machine

**Commit**: `docs(specs): the cost of gradients`

---

### Phase 4: The Book (one lane)

#### T37: The Book

**What**: In the host chapter: the gradient of the Comparator's edge, the table it prints, one missing gradient, and `method = "gradient"` in the sizing section. One paragraph on why an event moves; the details go to the in-depth chapter.

**Note**: The in-depth chapter says the known limit in one line, as §23.3 has it: a wave that turns and turns back between two stages of one step leaves no trace in the values of the run, nor in its derivatives.

**Where**: `docs/book/content.html`
**Also touches**: `tests/book/{host.rs,inventory.tsv}`
**Depends on**: T36
**Requirement**: GRD-14
**Lane**: book
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] each listing is held to the binary
- [ ] `python3 docs/book/build.py` has run
- [ ] C41: `host::the_gradient_of_an_edge_is_listed_and_runs` passes (`run book`)

**Tests**: `tests/book/host.rs`
**Gate**: `Run book`

**Commit**: `docs(book): the gradient of an edge`

---

#### T38: Artifacts and the user's Book review

**What**: Republish the Book and the Spec; hand both to the user; write their words in `## Handoff`.

**Where**: `docs/book/index.html`
**Also touches**: the two artifacts
**Depends on**: T37
**Requirement**: GRD-14
**Lane**: book
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the links are in `## Handoff`
- [ ] the user's review is quoted, or the feature waits

**Tests**: `Run book`
**Gate**: `Run book`

**Commit**: `docs(book): rebuild with gradients`

---

### Phase 5: Verification and close

#### T39: Verify the solver

**What**: An Opus that wrote none of it judges the checks of GRD-04 to GRD-11, GRD-13, GRD-16 and GRD-17. Examples nobody named: a slope of 1 V/s at a crossing; a reaction that reads the crossed quantity again; a param that is 0; an inductor whose current jumps; an event on the stop time.

**Where**: `.specs/features/gradients/verification.md`
**Also touches**: the fixes
**Depends on**: T38
**Requirement**: GRD-04 to GRD-11, GRD-13, GRD-16, GRD-17
**Lane**: close
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] one row per check: would its test fail if the claim were false
- [ ] a silent 0 is a finding

**Tests**: review: reruns the targets of its checks
**Gate**: Build; the `Run` lines of its checks

**Commit**: `docs(specs): verify the solver's gradients`

---

#### T40: Verify the host, the search and the documents

**What**: The same for GRD-01 to GRD-03, GRD-12, GRD-14 and GRD-15. Examples nobody named: the same param twice; a swept param as a gradient; `mc` with `gradients`; an optimum on a box's face; one infeasible start.

**Where**: `.specs/features/gradients/verification.md`
**Also touches**: the fixes
**Depends on**: T38
**Requirement**: GRD-01 to GRD-03, GRD-12, GRD-14, GRD-15
**Lane**: close
**Executor**: Opus implements, another Opus verifies

**Done when**:
- [ ] one row per check
- [ ] regressions are judged against `main`

**Tests**: review: reruns the targets of its checks
**Gate**: Build; the `Run` lines of its checks

**Commit**: `docs(specs): verify the host's gradients`

---

#### T41: The gate and the close

**What**: `check_proofs.py gradients`, then the full gate once; STATE.md's decision (forward sensitivities, differences at reactions, no lanes); `host-iii` told what changed in the protocol.

**Where**: `.specs/STATE.md`
**Also touches**: `proofs.md`, `tasks.md`
**Depends on**: T39, T40
**Requirement**: every requirement
**Lane**: close
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the three stages are green, none run twice
- [ ] `validate_verification.py gradients` exits 0

**Tests**: the full gate
**Gate**: full

**Commit**: `docs(specs): close gradients`

---

## Checks

One check per acceptance criterion of `spec.md`, and two for the parts no criterion sees alone.

**C1** - the params that reach a contribution, a probe-reading expression or an event time are gradient params, one that reaches only an `after` included (GRD-01, AC 1)
Proof: run plan | test gradient_reads::a_param_that_reaches_a_contribution_a_probe_or_an_event_has_a_gradient ... ok

**C2** - a param read by a condition alone is `Selects`, one that ends in non-floats `DiscreteOnly` (GRD-01, AC 2)
Proof: run plan | test gradient_reads::a_selecting_param_and_a_discrete_only_param_have_none ... ok

**C3** - one param per reason, in the metadata (GRD-02, AC 3)
Proof: run session | test gradients::each_param_says_whether_it_has_a_gradient_and_why_not ... ok

**C4** - `piperine info` has the column `gradient` (GRD-02, AC 4)
Proof: run cli | test gradients::info_lists_the_gradient_of_each_param ... ok

**C5** - an excluded param is `Excluded` and its request `E0809` (GRD-03, AC 5)
Proof: run session | test gradients::an_excluded_param_has_no_gradient ... ok

**C6** - the refusal names the path (GRD-03, AC 6)
Proof: run session | test gradients::an_exclusion_that_names_no_param_is_e0801 ... ok

**C7** - `op` and each point of `dc` give one value per signal, field and param (GRD-04, AC 1)
Proof: run host-gradients | test gradients::each_point_of_a_sweep_has_its_gradients ... ok

**C8** - one solve per output with 1 and with 8 params (GRD-04, AC 2)
Proof: run solver-op | test operating_point_gradients::eight_params_take_one_transposed_solve_for_each_unknown ... ok

**C9** - -1.875e-4 for `r1` (GRD-05, AC 3)
Proof: run host-gradients | test gradients::the_ratio_of_a_divider_by_the_chain_rule ... ok

**C10** - three derivatives under `SENSITIVITY` (GRD-13, operating point AC 4)
Proof: run parity | test gradients::sens_divider_agrees_with_ngspice ... ok

**C11** - the chain rule through a derived param, in the adjoint and here (GRD-17, operating point AC 5)
Proof: run solver-op | test operating_point_gradients::a_param_read_only_through_a_derived_param_is_not_zero ... ok

**C12** - every unknown's sensitivity along the run (GRD-06, transient AC 1)
Proof: run solver-transient | test gradients::an_rc_charge_follows_its_closed_form ... ok

**C13** - `1/k` for `vth` (GRD-07, transient AC 2 and AC 9)
Proof: run host-gradients | test gradient_events::the_edge_of_a_ramp_moves_by_one_over_its_slope ... ok

**C14** - 4.060058497e-4, the error falling by at least 3 at each halving of the step (GRD-07, transient AC 3)
Proof: run solver-transient | test gradients::a_source_dropped_at_the_crossing_carries_the_saltation ... ok

**C15** - a carrier written twice at one instant holds the second tangent (GRD-07, transient AC 4)
Proof: run host-gradients | test gradient_events::two_events_of_one_instant_apply_in_microstep_order ... ok

**C16** - 1 for `at(d)` and for `after d` (GRD-08, transient AC 5)
Proof: run host-gradients | test gradient_events::a_timer_and_a_delay_move_by_their_own_derivative ... ok

**C17** - a sample at a fixed time by its closed form; at the crossing 0 for `R` and 1 for `vth` (GRD-09, transient AC 6)
Proof: run host-gradients | test gradient_events::a_sample_at_a_moving_instant ... ok

**C18** - a `bool` and an integer commit hold no tangent; the time they cause moves (GRD-09, transient AC 7)
Proof: run digital | test tangents::a_commit_that_is_not_real_sets_none ... ok

**C19** - the reader keeps the tangent of the other reads (GRD-09, transient AC 8)
Proof: run digital | test definition_tangents::a_logic_carrier_gives_none_to_its_reader_and_a_real_in_an_option_is_refused ... ok

**C20** - `gradient_swap.msl`'s ordered case and the step that lands on another event (GRD-13, transient AC 10)
Proof: run host-gradients | test gradient_events::a_run_that_crosses_events_agrees_with_the_finite_difference ... ok

**C21** - the output at 50 µs against the capacitance (GRD-13, transient AC 11)
Proof: run host-gradients | test gradients::a_closed_loop_buck_agrees_with_the_finite_difference ... ok

**C22** - `t` of the previous accepted point (GRD-16, transient AC 12)
Proof: run host-gradients | test gradients::last_accepted_has_the_sensitivity_of_the_point_before ... ok

**C23** - the same live state after 1e3 and 1e5 steps (GRD-06, transient AC 13)
Proof: run solver-transient | test gradients::the_memory_of_a_long_run_is_that_of_a_short_one ... ok

**C24** - both sides of `sqrt(eps/a) = ttol`; the message names the `cross` and `t*` (GRD-10, no gradient AC 1)
Proof: run host-gradients | test gradient_events::a_crossing_within_ttol_of_its_extremum_is_e0807 ... ok

**C25** - a peak within 1e-6 of the threshold, one outside, two events that would swap (GRD-10, no gradient AC 2)
Proof: run host-gradients | test gradient_events::an_event_about_to_appear_or_to_swap_is_e0808 ... ok

**C26** - before anything compiles (GRD-10, no gradient AC 3)
Proof: run session | test gradients::a_param_with_no_gradient_is_e0809_with_its_reason ... ok

**C27** - the other circuit's records are numbers (GRD-10, no gradient AC 4)
Proof: run solver-transient | test gradients::a_crossing_that_grazes_has_no_derivative_by_what_moves_it ... ok

**C28** - `P0010` names the instance, in the place of what the reaction writes from what moves (GRD-10, no gradient AC 5; PARA REVISAO, was a refusal of the run)
Proof: run digital | test tangents::an_irreversible_reaction_is_refused_by_name ... ok

**C29** - rows, records and event times of 50 µs (GRD-11, AC 1)
Proof: run buck | test the_buck_with_gradients_prints_the_same_bytes ... ok

**C30** - the source and the plan are equal with an empty request (GRD-11, AC 2)
Proof: run transpile | test param_partials::no_request_generates_the_source_of_today ... ok

**C31** - number or diagnostic; a `None` field has none (GRD-12, reading AC 1)
Proof: run session | test gradients::an_entry_per_record_field_and_param ... ok

**C32** - the four columns, a code in place of a value (GRD-12, reading AC 2)
Proof: run cli | test gradients::the_gradient_table_follows_the_run ... ok

**C33** - `d(<signal>)/d(<param>)` on the run's own rows (GRD-12, reading AC 3)
Proof: run session | test gradients::a_transient_gains_columns_and_no_rows ... ok

**C34** - each of the seven (GRD-12, reading AC 4)
Proof: run session | test gradients::an_analysis_with_no_gradient_is_refused_by_name ... ok

**C35** - the divider's value and a `NoGradient` with its code (GRD-12, reading AC 5)
Proof: run py | tests/test_gradients.py::test_the_outcome_holds_numbers_and_no_gradient PASSED

**C36** - the search moves by the gradients of objectives and constraints inside the boxes (GRD-15, AC 1)
Proof: run api-host | test batch_gradient_search::two_objectives_end_at_their_corner ... ok

**C37** - `r = 1e4`, `c = 1e-9` under `OPTIMUM` (GRD-15, AC 2)
Proof: run api-host | test batch_gradient_search::size_rc_in_at_most_forty_candidates ... ok

**C38** - no candidate ran (GRD-15, AC 3)
Proof: run api-host | test batch_gradient_search::a_vary_param_with_no_gradient_is_e0809 ... ok

**C39** - `P0010` naming both keys (GRD-15, AC 4)
Proof: run api-host | test batch_gradient_search::a_yield_has_no_gradient ... ok

**C40** - and ends with the diagnostic (GRD-15, AC 5)
Proof: run api-host | test batch_gradient_search::a_missing_gradient_halves_the_region ... ok

**C41** - the Comparator's listing (GRD-14, AC 1)
Proof: run book | test host::the_gradient_of_an_edge_is_listed_and_runs ... ok

**C42** - H8, the method and the three codes are gone (GRD-14, AC 2)
Proof: run guards | test gradients::gaps_lists_no_gradient_row ... ok

**C43** - §6.1.2 has the rule (GRD-16, documents AC 3)
Proof: run guards | test gradients::the_abi_says_how_a_last_accepted_term_is_differentiated ... ok

**C44** - the four stages against the derivative written by hand, and a delayed ramp in `k` and `td` (GRD-06, transient AC 1)
Proof: run analog | test stage_tangent::each_stage_is_differentiated_as_computed ... ok

**C45** - three solved, one infeasible, Beale's (GRD-15, AC 1)
Proof: run api-lib | test batch::linear_program::tests::five_programs_by_hand ... ok

## Handoff

**Dispatched:** nothing yet
