# Live and Fast Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: activate it by name and follow its Execute flow and Critical
Rules. If the skill cannot be activated, STOP and tell the user.

---

**Spec**: `spec.md`. **Design**: `design.md`. **Amendments, ready to apply**: `amendments.md`. **Status**: APPROVED (user, 2026-12-29); the
tasks are written for the recommended answers to Q1 to Q5. **Base**: `fix/after-closing` (or `main` once it holds it).

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`
**Run guards**: `cargo test -p piperine-repository-guards`
**Run solver**: `cargo test -p piperine-solver`
**Run api**: (name the test; the target is long) `cargo test -p piperine-api --test session`
**Run fast**: `cargo test -p piperine-api --test analyses fast_mode`
**Run live**: `cargo test -p piperine-api --test host live_rows`
**Run cli**: `cargo test -p piperine-cli`
**Run python**: the installed-package `pytest` of `crates/piperine-python`, the files this feature names

`Run api` names one test of its target, which is long.

Executors: **Sonnet** for every task; an independent **Opus** verifies each phase (an author never verifies). At most
four agents, at most three heavy lanes.

Rules every task follows:

- **Environment.** One worktree a lane, a `CARGO_TARGET_DIR` of its own, `PIPERINE_CACHE_DIR` beside it,
  `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`; every build or run inside
  `systemd-run --user --scope -p MemoryMax=6G -p MemorySwapMax=0 -p CPUQuota=300% nice -n 19`. Never `pkill`, never
  kill a parent process, no `git stash`.
- **The normal mode does not move.** No task changes a step, a table, a record or an error text of a run that gives no
  fast step. T2 pins it before T3 changes anything; a difference is a defect of the task.
- **No case for one device or circuit.** The fast rules read the step, its kind and the bound (LF-F12).
- **Tests are few and take seconds.** No new target: `fast_mode` is a module of the target `analyses`, and
  `live_rows` one of `host`; each under 20 s in a dev build with a warm compile cache; no test compares wall time.
- **Code rules of `CLAUDE.md`**: no free function, full words, a doc comment on every item, no macro, no `unwrap` on a
  user path.

## Execution plan

```
Phase 1 (fast, solver)   T1 -> T2 -> T3
Phase 2 (fast, hosts)    T4 -> { T5, T6, T7 } in parallel
Phase 3 (live)           T8 -> { T9, T10, T11 } in parallel        (independent of phases 1 and 2: may start at once)
Phase 4 (text)           T12 (spec, Book, README), T13 (close)
```

Phases 1 and 3 share no file and run in two lanes from the start. T5 and T9 both edit `commands/run.rs`, T7 and T10
both edit `commands/repl.rs`, T6 and T11 both edit `piperine-python`: each pair is one lane, in that order.

## Phase 1: fast in the solver

### T1: the option (S)  -- DONE
`fast_step: Option<f64>` in `TransientAnalysisOptions`, with its doc; `TransientAnalysisOptions::truncation_floor()`
gives it bounded by `max_time_step`. No behaviour yet. **Gate**: Build; Run solver.

### T2: the pins of the normal mode (S)  -- DONE
`crates/piperine-api/tests/analyses/fast_mode.rs`: three designs in MSL, each a few lines (a buck stage with a switch, a diode with
`cjo` and a PWM in logic; a 5-stage MOS1 ring; an LC tank), run normal: the accepted steps, the rejections and a hash of
the table are pinned exactly, taken on the commit before T3. **Gate**: Run fast. Covers LF-F6.

### T3: the four places (M)  -- DONE
`step_control.rs` and `attempt.rs` as `design.md` §2: the truncation gate, the proposal and the truncation retake, the
step after a jump and the restart, the cap. `FastCounts` beside `SolverStats` (untested steps and their time, the worst
error with its state and time, raised bounds, close points and the closest). Then, in `fast_mode`: fast at stop/1000 on
the three designs: steps at most a fifth of normal on the buck; its mean within 1 %; the instants of its `level` records
equal to the normal run's to the tick (duty exact); the ring's frequency within 1 %; the tank's amplitude within 1 % at
50 steps a period and under 70 % at 4 (it must damp, not ring falsely); the T2 pins unchanged. Measure `worst_error` on
the buck at a duty of 0.4 and at an on-time of a twentieth of the fast step and write both figures in `verification.md`
(design §4). **Gate**: Build; Run solver; Run fast; Run guards. Covers LF-F1 to LF-F6, LF-F12.

## Phase 2: fast in the hosts

### T4: the run keys and the report (M)  -- DONE
`fast` and `fast_step` in `RequestOverrides`, the run table and `RequestOptions`; the default of LF-F11; the refusals of
LF-F9 and LF-F10; `FastReport` in `RunOutcome` with the state's path resolved; `Table` says the fast step. Tests in
`fast_mode`: the report's fields on the buck, the three refusals. **Gate**: Build; Run fast; Run api (the request
tests). Covers LF-F7, LF-F9 to LF-F11.

### T5: the command (S) [P with T6, T7]  -- DONE
`--fast`, `--fast-step <SECONDS>` in the argument table; the header says `fast (step ...)`; the closing lines of
design §4 on standard error; the raw file's title and the plot's title say it; `piperine test` prints `fast` on the
verdict line. **Gate**: Run cli. Covers LF-F8 for the command.

### T6: Python (S) [P with T5, T7]  -- DONE
`fast=True` or `fast=<seconds>` among the overrides; `Outcome.fast`; rows in `host_surface.tsv`. **Gate**: Run python.
Covers LF-F8 for Python.

### T7: the REPL (S) [P with T5, T6]  -- DONE
`fast <seconds>`, `fast on`, `fast off` before `run`; the header line says it. **Gate**: Run cli.

## Phase 3: live

### T8: rows of every analysis, and a cancelled sweep keeps them (M)  -- DONE
One `sink.row` where each row is made in the session's `dc`, `ac`, `noise` and `sp` runs, and where the tables of `op`,
`tf`, `pz`, `sens` and `pss` are finished; a `Cancelled` from the solver in those runs keeps the rows and ends the
session `Finished`. Module `live_rows` of the target `host`: one design, each analysis once, a sink that counts: the rows handed equal the
table's, in order; a `dc` sweep cancelled from the sink after its third row has three rows in `Session::table`; a
transient suspended twice and gone on with has the table and records of one never suspended, normal and fast.
**Gate**: Build; Run live. Covers LF-L1 to LF-L4.

### T9: the command (S) [P with T10, T11; after T5]  -- DONE
The interrupt handler (design D1) that cancels the run's token, a second interrupt ends the process; on a stopped run
the outputs are flushed, the table made is printed with `stopped at t = ...`, status 130; `--csv -` and `--records -`.
One test that sends the interrupt to a child process running a long transient. **Gate**: Run cli; Run guards (the new
dependency is listed in the boundaries allowance). Covers LF-L5, LF-L7.

### T10: the REPL (S) [P with T9, T11; after T7]  -- DONE
An interrupt during `run` or `continue` suspends; `continue` with no argument goes on to the stop. **Gate**: Run cli.
Covers LF-L6.

### T11: Python (S) [P with T9, T10; after T6]  -- DONE
The rows of every analysis reach `sink.row`; `KeyboardInterrupt` during `run_until` leaves the session suspended with
its table. **Gate**: Run python. Covers LF-L8.

## Phase 4: text and close

### T12: the specification, the Book, the README (S; Fable writes, the user reviews the Book change)
Apply `amendments.md` to `docs/spec`; one section in the Book's chapter on the transient ("Fast: when you only want to
see it move", with the rule of thumb and the tank's figures, its listing held by a row of `tests/book/inventory.tsv`);
one line in the README's command list. Republish the Book and Spec artifacts. **Gate**: `cargo test -p piperine --test
book` for the chapter touched; the documentation guard.

### T13: verification and the full gate (the Verifier)
One check for each requirement against its test; then the full gate once (the Build line, `cargo test --workspace`, the
buck stage), since the feature closes with v0.5.0.

## Checks

One claim a requirement, each with the test that proves it. The lines of phase 1; a phase adds its own.

- C1 (LF-F1): a step no longer than the fast step is accepted untested and counted.
  Proof: run fast | test fast_mode::a_fast_buck_keeps_its_mean_and_instants_and_reports_what_it_did_not_check ... ok
- C2 (LF-F2): no step under the fast step is proposed after an accepted step.
  Proof: run fast | test fast_mode::a_fast_oscillator_keeps_what_its_steps_see_and_loses_the_rest ... ok
- C3 (LF-F2): a step the truncation test rejects is retaken no shorter than the fast step.
  Proof: run fast | test fast_mode::a_fast_run_goes_under_the_fast_step_for_newton_and_not_for_the_truncation_error ... ok
- C4 (LF-F2): the restart after a host write is no shorter than the fast step.
  Proof: run fast | test fast_mode::a_fast_oscillator_keeps_what_its_steps_see_and_loses_the_rest ... ok
- C5 (LF-F3): a `bound_step` shorter than the fast step binds as the fast step, and crossings are still located (LF-F4).
  Proof: run fast | test fast_mode::a_fast_run_raises_a_bound_and_still_locates_each_crossing ... ok
- C6 (LF-F4): the instants of a fast run are those of the normal run, to the bit.
  Proof: run fast | test fast_mode::a_fast_buck_keeps_its_mean_and_instants_and_reports_what_it_did_not_check ... ok
- C7 (LF-F5): a step Newton does not converge is cut below the fast step, and the run finishes.
  Proof: run fast | test fast_mode::a_fast_run_goes_under_the_fast_step_for_newton_and_not_for_the_truncation_error ... ok
- C8 (LF-F6): a run with no fast step keeps its steps, rejections, table and records (`Circuit::run` holds every normal run to its pin: the buck, the ring and the tank).
  Proof: run fast | test fast_mode::a_fast_oscillator_keeps_what_its_steps_see_and_loses_the_rest ... ok
- C9 (LF-F12): one rule serves a switching stage, a ring and an oscillator.
  Proof: run fast | test fast_mode::a_fast_ring_keeps_its_frequency ... ok
- C10 (LF-F7, LF-F11): a fast run reports what it did not check, its table says the step, and `fast` alone is the stop time over 1000; a normal run does neither.
  Proof: run fast | test fast_mode::a_fast_buck_keeps_its_mean_and_instants_and_reports_what_it_did_not_check ... ok
- C11 (LF-F9, LF-F10): a run that cannot be fast is refused before it starts with `P0010` naming the key.
  Proof: run fast | test fast_mode::a_run_that_cannot_be_fast_is_refused_before_it_starts ... ok
- C13 (LF-F8): every result the command line shows of a fast run says that it is one and at which step: header, closing lines, raw title, plot, verdict line and shell.
  Proof: run cli | test fast::every_result_of_a_fast_run_says_it_is_fast ... ok
- C14 (LF-F7): a fast run counts a pulse shorter than its fast step, warns of it with the time and node of the first, and counts none of the same circuit at its honest duty.
  Proof: run fast | test fast_mode::a_fast_run_counts_a_pulse_shorter_than_its_fast_step ... ok

## How Volterine takes it

Done in Volterine's repository, after T4 (fast) and T8 (live) are pushed:

1. **Pin.** `crates/core/Cargo.toml` pins the four `piperine-*` crates to the commit of `plan/live-and-fast` that holds
   T4 and T8 (today it pins `8b5e8bcb`); the tag `v0.5.0` when it exists.
2. **Fast.** `RunOrder` gains the fast step; the editor gives the time of one pixel column of the plot (stop divided by
   the plot's width), or a choice of the person's. `Piperine::overrides` passes it as `fast_step`. The result's badge
   reads `RunOutcome.fast`.
3. **Pause.** `Piperine::once` calls `Session::run_until(&[], None, &mut watch)` in a loop in place of `Session::run`:
   `StopReason::Cancelled` is a pause (the session is kept), the token's reset and the next call go on,
   `StopReason::StopTime` or `Finished` end. Stop is a pause that is not gone on with: `Session::table` has the rows.
4. **Events it reads**, all existing: `RunSink::row` (now for `dc`, `ac`, `noise` and `sp` too), `RunSink::record`,
   `RunSink::progress`, `Session::state`. No new event type.
5. **`EdgeStep`** (spec Q4): its `finest_edge_step` stays for the normal mode; in fast it is lifted by the solver and
   Volterine sets nothing.

## Later work, not in v0.5.0

Backward Euler for fast; a window compared in both modes to tell a person where fast lied; fast for `pss` and for
gradients; the growth limit and the tenth-of-the-gap rule of the normal mode (spec Q5, with `design.md` §1 as
evidence); live rows inside each point of a batch.
