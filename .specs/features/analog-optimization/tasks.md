# Analog Optimization Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: activate it by name and follow its Execute flow and Critical
Rules. If the skill cannot be activated, STOP and tell the user.

---

**Spec**: `spec.md`. **Design**: `design.md`. **Status**: APPROVED by the user, 2026-12-28; Q1 to Q6 as recommended
(the tasks are written for the recommended answers; T31, T40, T50 to T53 and T61 change if an answer differs).
**Base**: `main` once `spec-closure` is on it.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`
**Run guards**: `cargo test -p piperine-repository-guards`
**Run analog**: `cargo test -p piperine-analog-solver`
**Run solver**: `cargo test -p piperine-solver`
**Run digital**: `cargo test -p piperine-digital-solver`
**Run abi**: `cargo test -p piperine-abi`
**Run transpile**: `cargo test -p piperine-transpile`
**Run pins**: `cargo test -p piperine-parity --test analog_counts`
**Run integrated**: `cargo test -p piperine --test integrated`
**Run bench**: `ANALOG_BENCH_WAVE=<0|1|2> taskset -c 2 cargo test --release -p piperine-parity --test analog_bench -- --nocapture`
Note on `Run bench`: alone on the machine, ngspice 47 on `PATH`; never beside another job; never part of a gate.

Executors: **Sonnet** for every task (the user's rule). An independent **Opus** verifies each phase (author never
verifies); when a phase's verification has failed more than three times, the corrections that follow are made by Opus.
At most four agents, at most three heavy lanes.

Rules every task follows (repeated so a worker needs no other file):

- **Environment.** One worktree a lane; `CARGO_TARGET_DIR` of its own outside `/var/tmp` when that disk is under 15 GB
  free; `PIPERINE_CACHE_DIR` beside it (never `~/.cache/piperine`); `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`.
  Every build or run inside `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0 -p CPUQuota=300% nice -n 19`.
  Never `pkill`, never kill a parent process; stop only what you started, by its id. No `git stash`.
- **Gate policy.** Per task: the Build line, the crates it touched, and what its Gate names. The full gate once, in T62.
- **Nothing a run computes changes** in phases 0 to 2: no record, table, observation or error text. An optimization task
  edits no assertion; it may edit a test only where the test names a renamed item, and the transpile goldens where T2b
  says so. A difference is a defect of the task.
- **The step control is not touched** (spec non-negotiable 2). `Run pins` is part of every gate from T1 on.
- **No tolerance moves**; `crates/piperine-parity/src/contract.rs` is not edited.
- **No special case.** If a cure needs to know which device or circuit it is looking at, stop and report.
- **Code rules** of `CLAUDE.md`: no free function, no macro, `unsafe` only in `raw.rs`, `thunk.rs`, `caller.rs`, a `///`
  on every item, full words, no `#[allow]`. A counter a test reads is a documented method of the type it measures.
- **Report the gain.** Each task of phases 1 to 3 ends with `Run bench` (wave 0) before and after, on a machine as
  quiet as it gets, and writes the three `GATE` lines into `proofs.md`. A gain under a third of the estimate: stop, report.
- **Commits**: conventional type, one task a commit, trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`;
  push after each task.

## Execution plan

```
Phase 0   T1 ── T1b                                   (one lane; everything waits for it)
Phase 1   Lane A: T3 → T4 → T5 → T6 → T7              (solver: analog-solver, abi/caller.rs)
          Lane B: T2 → T2b                            (library: abi/lens.rs, transpile runtime and printer)
          Lane C: T8                                  (digital-solver, solver/analyses/adapters)
Phase 2   Lane A: T10 → T11 → T12 → T13               (after T7)
          verification of waves 1 (Opus) → T14 bench of record, wave 1
Phase 3   T50 (measure, decide) → T51 | T52 | T53 | T54, each only on its condition
Phase 4   Lane B: T20 → T21 → T24(conditional)        (may start when T2b is done; independent of lane A)
          Lane A: T22 → T23                           (after T13: both touch `device/`)
Phase 5   Lane C: T30 → T31 → T32 → T33 → T34         (may start when T8 is done)
Phase 6   Lane D: T40, T41, T42, T43                  (independent; any time after phase 0)
Close     T60 documents → T61 Book paragraph → T62 full gate → T63 final verification (Opus)
```

Lanes A, B and C run side by side in phase 1; D is light and takes the fourth agent. Phase 3 never runs beside the bench.

## Phase 0: the bench of record and the pins (AO-P0)

### T1: `analog_counts` and `analog_bench`
- **What**: `CallCounts` on `Assembly` (calls asked and made, by kind of pass; a documented method); the test target
  `analog_counts` (three cases cut short, every count held with `==`: AO-12); the target `analog_bench`
  (`test = false`, `GATE` lines of AO-10, ngspice run by `piperine-parity`'s existing runner, best of three).
- **Where**: `crates/piperine-analog-solver/src/device/assembly.rs` (counts only), `crates/piperine-solver/src/circuit/result.rs`
  (`SolverStats` carries them), `crates/piperine-parity/tests/analog_counts.rs`, `tests/analog_bench.rs`, `Cargo.toml`
  of the crate, decks under `crates/piperine-parity/tests/bench/` (the three of `design.md` §12, the ladder generated by
  the test, not stored), the guards' `target_plan.tsv`, `ON_DEMAND_TARGETS`, a `--no-run` line of `examples/buck/README.md`.
- **Reuses**: `iteration_bench.rs` (the `GATE` line form), `StepStatistics`, `SharedTwin`.
- **Done when**: `Run pins` passes; `Run bench` prints three lines; Build and guards clean.
- **Gate**: Build, `Run guards`, `Run pins`.

### T1b: the baseline
- **What**: on a quiet machine, `Run bench` three times; `baseline.md` with the lines, the machine's state, `rustc` time
  and peak memory of the BSIM4, SOI and buck designs (`compile_bench`), bytes per instance (`instance_bytes.rs`), and the
  share table of `design.md` §1 taken again with `perf` (commands of §12). The baseline's run times go into
  `analog_bench.rs` as the figures its factors are over.
- **Depends**: T1. **Gate**: none (measurement). **Done when**: `baseline.md` is pushed and the user has seen it.

## Phase 1: the call path (AO-P1)

### T2: accessors inlined (AO-20, first part) [P with T3, T8]
- **What**: `#[inline]` on the accessors of `FunctionFrameLens`, `ReactionFrameLens`, `FrameBuffers`, `FrameRead`, of
  `Carried` for the plain types, `PinTag`, `Word`, and of `PreparedPin` (`at`, `of`, `holds_mark`, `sound`, `raise`;
  `fail` stays cold). A test in `call_path` compiles a BSIM4 and holds that the text of its `terms` calls none of them.
- **Where**: `crates/piperine-abi/src/lens.rs`, `crates/piperine-transpile/src/runtime/{pin,prepared}.rs`,
  `crates/piperine-transpile/tests/call_path.rs`.
- **Expected**: -11 % of the instructions of 100 BSIM4 (measured in scratch). **Bound**: `rustc` time of the three
  designs within 5 % of `baseline.md`; over it, keep the prepared-value accessors only and report.
- **Gate**: Build, `Run abi`, `Run transpile`, `Run pins`, `Run integrated`.

### T2b: the wrapper reads its frame once (AO-20, second part)
- **What**: `FunctionFrameLens::reads`, `writes_mut`, `partials_mut` (borrowed views, checked once against the counts the
  wrapper was printed with); the printer of a function's wrapper uses them. Hand-written devices keep the accessors.
- **Where**: `crates/piperine-abi/src/lens.rs`, `crates/piperine-transpile/src/print/analog/` (the frame printer,
  `written_terms.rs`), the transpile goldens (re-pinned exactly, the one permitted edit of assertions in this phase).
- **Depends**: T2. **Gate**: as T2, plus `cargo test -p piperine-parity --test spice_partials`.

### T3: `BoundCall` (AO-21) [P with T2, T8]
- **What**: `DeviceHandle::bind_call` and `BoundCall::call` as in `design.md` §5; `FnState` holds one; a call allocates
  nothing, converts no text, checks no length (tests: `HeapCounter` over 1 000 calls; a counter of `check_buffers`).
- **Where**: `crates/piperine-abi/src/caller.rs`, `crates/piperine-analog-solver/src/device/{assembly,plan}.rs`.
- **Gate**: Build, `Run abi`, `Run analog`, `Run solver`, `Run pins`, `Run integrated`.

### T4: `PassProgram` (AO-22)
- **What**: per (shape, kind of pass) the ordered functions and what follows each; `InstanceEvaluation::run` walks it.
  The order is today's (a test compares the two orders for every shape of the std before the filter is removed).
- **Where**: `device/plan.rs`, `device/assembly.rs`. **Depends**: T3. **Gate**: as T3.

### T5: `ReadGather` (AO-23)
- **What**: the solve reads of a function as index lists; words copied and compared; `ReadTable` keeps the discrete reads.
- **Where**: `device/read_table.rs`, `device/assembly.rs`. **Depends**: T4. **Gate**: as T3.

### T6: `InstanceArena` (AO-26)
- **What**: read bytes, write buffers, partials and held limits of all instances as runs of four buffers of the
  assembly; `FnState` holds offsets; snapshots copy runs; an instance with nothing to do is passed over by one comparison.
- **Where**: `device/` (new `instance_arena.rs`), `assembly.rs`, `limit.rs`, `watch.rs`, `differentiation.rs`,
  `small_signal.rs`, `workers.rs` (the split by threads takes disjoint runs).
- **Depends**: T5. **Bound**: bytes per instance at most `baseline.md`'s. **Gate**: as T3, plus
  `cargo test -p piperine-api --test memory`, and the analyses targets of `piperine-api`.
- **Note**: the largest task of the phase; if it does not fit one session, split at "buffers moved" / "skip by comparison".

### T7: one finiteness test (AO-24)
- **What**: the test moves to where a value is read into a stamp or a history; on a non-finite sum the walk of today
  runs for that instance and raises today's error. Tests: every existing non-finite case unedited; one new case per
  kind of cell (a value, a partial, a limit, a response, a source) holds the text.
- **Where**: `device/assembly.rs`, `stamp_validation.rs`. **Depends**: T6. **Gate**: as T3.

### T8: a reaction's reads bound once (AO-25) [P with T2, T3]
- **What**: `ReactionRun` keeps the resolved places of each reaction's reads and refills pointers only on a new store
  revision; the same for a function of the digital side (`FunctionRun`).
- **Where**: `crates/piperine-digital-solver/src/run.rs`, `store.rs`, `crates/piperine-solver/src/analyses/adapters/digital.rs`.
- **Expected**: BSIM4 8.1 -> 2 %; buck 12.7 -> 8 %. **Gate**: Build, `Run digital`, `Run solver`, `Run pins`,
  `Run integrated`, `cargo test -p piperine-parity --test buck_dpwm`; the digital bench's `GATE` lines no worse.

## Phase 2: stamps as a table (AO-P2)

### T10: `StampProgram`, recorded (AO-30)
- **What**: the entries of `design.md` §6, generated by recording today's walk at the first stamping of each kind of
  stage; not used yet. A test stamps the three iteration decks and the parity twins both ways and holds matrix and right
  side with `==`.
- **Where**: `device/` (new `stamp_program.rs`), `math/linear.rs` (`StampList` gives its slots). **Depends**: T7.
- **Gate**: Build, `Run analog`, `Run solver`, `Run pins`.

### T11: an iteration runs the program
- **What**: `Assembly::assemble` runs the entries; `Limits::linear` stays for the histories. The comparison test of T10
  stays on until T13. **Depends**: T10. **Gate**: as T3, plus one parity family a device kind
  (`cargo test -p piperine-parity --test spice -- <family>` as `examples/buck/README.md` lists them).

### T12: the defined unknowns read the program (AO-31)
- **Where**: `math/defined.rs`, `math/newton_raphson.rs` (the gather only; the iteration is not touched).
- **Depends**: T11. **Gate**: as T11.

### T13: the old walk is removed (AO-32)
- **What**: `FlowStamp`, `DdtStamp` and the others keep what the recorder and the small-signal paths need; the per-iteration
  walk goes; the comparison test goes with it. **Depends**: T12. **Gate**: as T11, plus `Run guards`.

### T14: the bench of record, wave 1
- **What**: `ANALOG_BENCH_WAVE=1 Run bench` on a quiet machine; lines, shares (`perf`) and the comparison with
  `baseline.md` into `proofs.md`; compile time, memory and bytes per instance beside their bounds.
- **Depends**: T2b, T8, T13 and the phase verification. **Done when**: three `PASS`, or a report of what is missing.

## Phase 3: wave 2, conditional (AO-P3)

### T50: read the bench and decide
- **What**: from T14's shares, state for each of AO-40 to AO-43 whether its condition holds; a note in `proofs.md`.
  The user is told which are built. **Depends**: T14.

### T51: the writes that are wanted (AO-40; only if the values at a solution are over 15 % of a run)
- **Where**: `docs/abi/part_iii_code.md` §8.4 and Annex D (text first), `crates/piperine-abi/src/raw.rs`, `lens.rs`,
  `caller.rs`, `piperine-abi-conformance`, `crates/piperine-ir/src/differentiate/` (narrowing over the writes asked),
  the printer of a function. `MINOR` + 1. **Gate**: Build, `Run abi`, `Run transpile`, `Run pins`, conformance, integrated.

### T52: an iteration's functions in one call (AO-41; only if limit calls are over 10 % of a run)
- **Where**: ABI text first (`part_ii_tables.md`, `part_iii_code.md`, Annex D), then `raw.rs`, `thunk.rs`, `caller.rs`,
  `piperine-plan` (the pass of a body), the printer, `device/assembly.rs`. `MINOR` + 1. **Gate**: as T51.

### T53: fill and solve (AO-42; only if over 15 % of a run)
- **What**: profile first; a note of design in `design.md` §8 before any code; then the task that note defines.

### T54: threads (AO-43)
- **What**: 1 000 BSIM4 with 1, 2, 4, 8 threads, quiet machine; a table in `proofs.md`; the default changes only at
  1.5 times with 4 threads, with the user's word.

## Phase 4: the models (AO-P4)

### T20: HiSIM2, the demand of a call (AO-50)
- **What**: derivative-writer design 6c, cause one. **Where**: `crates/piperine-ir/src/differentiate/` (the lane
  analysis, `PartialWriter::lane_function`, `RootNarrowing`), `crates/piperine-transpile/tests/print/source_size.rs`
  (ceilings: moved only upward for the count of functions, with the figures in the commit).
- **Bound**: one `terms` of HiSIM2 at most 150 000 instructions (`impl/closing.sh` of the derivative lane, copied into
  the task's proof); records of the five big decks the same bytes; `rustc` of HiSIM2 no slower.
- **Gate**: Build, `cargo test -p piperine-ir`, `Run transpile`, `written_partials`, `spice_partials`, the HiSIM2 parity cells.

### T21: coupled lines on the written path (AO-51)
- **What**: dense locals keep one tangent array and one loop over lanes; the size limit that keeps the dual path goes;
  eight coupled lines build under 60 s and 2 GB (a test with `HeapCounter` of the printer and a timed `rustc`).
- **Where**: `differentiate/`, `crates/piperine-transpile/src/print/`. **Depends**: T20. **Gate**: as T20 + line parity.

### T22: an idle convolution (AO-52)
- **Where**: `device/convolution.rs`, `assembly.rs` (`prepare_convolutions`). **Depends**: T13.
- **Bound**: `idle.msl` against `plain.msl` (200 sites) within 10 %, rows equal. **Gate**: as T3 + the convolution targets.

### T23: bind once per shape (AO-53)
- **Where**: `crates/piperine-solver/src/circuit/bind.rs`. **Bound**: set-up of 1 000 BSIM4 no slower; bind share reported.

### T24: SOI's least cut (AO-54; only if the arithmetic is over 40 % of the SOI run in T14)
- **What**: design 6b with its oracle (dual numbers seeded at the same cut, `==`); re-pins inside ngspice's tolerance,
  each listed. Otherwise a paragraph in `verification.md` says why it was not built.

## Phase 5: convergence and accuracy (AO-P5)

### T30: floating body (AO-60)
- **What**: `pd.msl` of Book chapter 27 with `vg.dc=0.8`: find why the operating point at 1.9 V and the sweeps end in
  `E0505` and why an upward sweep leaves its branch; read ngspice's source stepping (`~/Git/ngspice-47`, read only);
  one rule of the continuation; a parity cell. A rule for this circuit alone is refused: report instead.
- **Where**: `crates/piperine-analog-solver/src/convergence.rs` (the continuation, not the transient controller),
  `crates/piperine-solver/src/analyses/dc.rs`.

### T31: reads between two points (AO-61, Q4 as recommended)
- **What**: the map of `/var/tmp/spec-closure/next-lane-inside-point.md` (copy it into the task's notes): the inside
  solution kept with the attempt, carried in `StepView`, read by `on_grid`; flows and variables of a row evaluated at the
  inside point; gradients straight; the `max_step` of `jump_step`'s test removed. No step, row or event is added.

### T36: small-signal values a model reports that its current does not follow

Seen by Volterine, by finite difference of the terminal current: `Hicum2` (gm, go), `HisimHv2` (gm, gds, gmbs, 5 to 15 %), `Bsim3SoiPd`
(gds, 3 to 8 %), `Bsim3SoiDd` (gm, gds), `Bsim4Soi` (gds); `Vbic` reports go with the other sign. Compare each with what ngspice 47
reports at the same bias: equal there, a note in the std beside the value; not equal, a defect to repair with a parity cell.

### T37: an operand that reads an assigned `let`, and a local known by its table

Two left-overs of the closing. (1) `v(x) +> slew(e, { let t = 1.0; t = 4.0; t }, r)` ends in `P0004`. The first repair (branch
`sc-assigned-let`, 665e783fa) was taken out: it lowered the block again without the contribution that places the operator, so a `for`
was no longer unrolled and the value came from the wrong point in silence (`loop_tracked.msl`: 0 in place of 6). The point must carry
its iteration, and a point not met is a loud error. (2) GAPS V38: a local known by its table and its number, so that mixing the tables of
the body, the drive and the reactions does not compile (about 300 places).

### T38: a chain of 24 converters ends in `E0501` as if it were a loop

Seen by Volterine: an operating point through 24 analog to digital and back converters in a row, with no loop, is refused after 20 rounds.
The bound should follow the depth of the design, or the message say that the rounds ran out, not that the state does not settle.

### T35: a half-bridge of plain NMOS into two coupled windings

`programs/lib.msl` (with `transformer.msl`): 24 V, 100 kHz, transistors with no capacitance. It ends in `E0508` at 5.83 ns, as the gate
crosses `vto`, on the build pinned by Volterine and on the build of 2026-12-28; it runs with the capacitances given. First run the same
circuit in ngspice 47: if it runs there, find the cause and cure it by a general rule; if it does not, write the row in `GAPS.md` and close.

### T32: simplex (AO-62) | T33: two slopes (AO-63) | T34: PSS with a state that holds a time (AO-64)
- Each as `/var/tmp/spec-closure/next-lane-solver-search.md` items 3 and 4 and the backlog's PSS entry say; T34 confirms
  on a BJT, `jfet2`, HiSIM2 and the lossy line before any repair. One commit each.

## Phase 6: diagnosis and upkeep (AO-P6)

- **T40** the warning for reads that are 0 by definition (AO-70, Q5): a `W` code, its fixture, Appendix rows.
- **T41** `CancelToken` during elaboration and `rustc` (AO-71): `crates/piperine-api`, `crates/piperine-transpile` (the build).
- **T42** the `session` target (AO-72): profile, repair, under 10 minutes on two cores; the cache bound lowered.
- **T43** Meyer and the graded junction written once (AO-73): `std/spice`; parity of every model that called a copy.

## Close

- **T60** documents: ABI Annex C and D sentences for the prepared calls and the stamp table (how a solver may keep
  them; no contract change in wave 1), `ARCHITECTURE.md`, `GAPS.md`, `ROADMAP.md`; the artifacts republished if the
  spec or the Book moved.
- **T61** (Q6 as recommended) the Book's paragraph on what a run costs beside ngspice and `--reltol`; written by Fable,
  held by a listing test; the user's Book review before merge.
- **T62** the full gate, once: Build with the `--no-run` lines, `cargo test --workspace`, the buck stage.
- **T63** final verification by an independent Opus: every AC of `spec.md`, regressions against `main`, new silent values.

## Checks (one per requirement)

| Req | Held by |
| --- | --- |
| AO-01, AO-07 | review in each phase verification; guards |
| AO-02 | `analog_counts` unchanged from T1 to T63 |
| AO-04, AO-06 | every existing suite unedited; T7's text cases; T10's `==` |
| AO-10 to 13 | T1 |
| AO-20 | T2's symbol test; T14 |
| AO-21 to 26 | T3's heap and counter tests; `CallCounts`; T14 |
| AO-30 to 32 | T10's comparison; T13 |
| AO-40 to 43 | T50's note; the conformance cases of T51, T52 |
| AO-50 to 54 | the bounds named in T20 to T24 |
| AO-60 to 64 | a cell or test each |
| AO-70 to 73 | a fixture or bound each |
