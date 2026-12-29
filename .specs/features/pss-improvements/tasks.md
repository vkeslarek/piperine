# PSS Improvements Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: activate it by name and follow its Execute flow and Critical
Rules. If the skill cannot be activated, STOP and tell the user.

---

**Spec**: `spec.md`. **Design**: `design.md`. **Status**: DRAFT; written for the recommended answers to Q1 to Q7.
**Base**: `main` once v0.5.0 and `fix/pss-timers` are on it.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`
**Run guards**: `cargo test -p piperine-repository-guards`
**Run plan**: `cargo test -p piperine-plan`
**Run abi**: `cargo test -p piperine-abi -p piperine-abi-conformance`
**Run solver**: `cargo test -p piperine-solver`
**Run closure**: `cargo test -p piperine-api --test pss_closure`
**Run twins**: `cargo test -p piperine-parity --test <the pss twins, by name>`

Executors: **Sonnet** for every task, one commit each; an independent **Opus** verifies each phase. At most four agents,
three heavy lanes. Environment, scopes and the rules of `CLAUDE.md` as in every feature: a worktree and a target a lane,
`PIPERINE_CACHE_DIR` beside it, no `pkill`, no `git stash`, never kill a parent process.

- **No name in the solver.** No task writes the name of a module, a timer or a device in `piperine-solver` or
  `piperine-analog-solver` (PS-A7); the guards' naming scan is part of each gate of phase 1.
- **The transient does not move.** No task edits the step control or a tolerance; a transient's steps and tables are
  those of the base.
- **One test target for the feature**, `pss_closure`, of small designs that each run in seconds; every case is written
  in T1 and no later task adds a target.

## Execution plan

```
Phase 0   T1
Phase 1   Lane A: T2 -> T3 -> T4 -> { T5, T6 }           (times)
Phase 2   Lane B: T7 -> T8 -> T9 -> T10                  (the whole state; starts after T1, beside lane A)
Phase 3   Lane C: T11 -> T12                             (the start state; after T7)
Phase 4   T13 (text), T14 (verification, the full gate)
```

Lanes A and B share `pss.rs` only in `verify_orbit`: T4 lands before T9, which rewrites around it.

## Phase 0

### T1: the cases, as they stand today (M)
`crates/piperine-api/tests/pss_closure/`, one small MSL design each, pinned to what the base does (the refusal's code and
net, or the wrong number): (a) a comparator with a `transition` output on a sine; (b) a clock made with `every` driving a
`D2A`; (c) a pulse source and a PWL source of `std::spice`; (d) a monitor with `since` on a clock; (e) the README's
bipolar amplifier; (f) a matched lossless line, no `tstab`; (g) a `convolve` with two rates (0.99 and 0.8 a period);
(h) 1 µF on a 5 V diode clamp; (i) an integrator closed by `tanh`; (j) an RC with a leak a thousand periods long;
(k) an `every` whose period is 1 / 3.5 of the run's. Each case's reference is a long transient of the same design, run
once and kept as a few numbers. Writes `verification.md` with, for (e), the term that does not close, and for (h) and
(i), the iteration at which the state leaves (design §2 and §4, "to confirm"). **Gate**: Run closure.

## Phase 1: times

### T2: weights and reaches in the plan (M)
The analysis of design §2 as a side table of the body's plan (`piperine-plan/src/digital/`), with its unit tests on
`every`, `since`, `transition`, a carrier written with two weights (falls to 0) and a weighted carrier read by a
comparison (falls to 0). **Gate**: Run plan; Run guards. PS-A1, PS-A2.

### T3: the two fields in the ABI (M)
`time_weight` and `time_reach` in the discrete pin's and the kept term's specification, raw layout and thunks; the
transpiler prints them from T2's table; `LibraryConformance`'s check; `docs/abi` (the pins chapter, the kept terms, the
annex of checks). **Gate**: Run abi; `cargo test -p piperine-transpile`. PS-A3.

### T4: the comparison (M)
`PeriodState::closes` in `piperine-solver` in place of the byte comparison, with the messages of design §2. Cases (a) to
(d) and (k) of T1 move to their new outcome: (a), (b), (c) find their orbit within the transient's reference; (d) and
(k) are refused with the new text. **Gate**: Run solver; Run closure; Run guards. PS-A4, PS-A5, PS-A7.

### T5: `transition` forgets at rest (S) [P with T6]
`std/analog.msl` and its listing in Part VII. Case (a) with an edge that rests for a whole period closes.
**Gate**: `cargo test -p piperine-language`; Run closure; the Book target if the listing is quoted. PS-A6.

### T6: kept terms (S to M) [P with T5]
The weight of a `last_accepted` term reaches the comparison of the unknowns' side; case (e) finds its orbit. If T1 found
the step size and not the instant, this task instead makes the kept step a part compared within the orbit's time
tolerance and says so in `verification.md`. **Gate**: Run solver; Run closure.

## Phase 2: the whole state

### T7: the period's state as a vector (M)
`PeriodState` reads and writes the histories of `delay` and `convolve` over their reach beside the unknowns; a shot from
a state written back is bit for bit the shot from the step it was read from. **Gate**: Run solver.

### T8: matrix-free Newton (L)
GMRES on `M − I` by one transient a vector, bounded (PS-B3); acceptance by the correction and a confirming period; the
dense matrix and Broyden removed. Cases (f), (g), (j) find their orbit within the reference with no `tstab`; the count of
transients of each case is pinned. **Gate**: Run solver; Run closure; Run twins (a re-pin is exact and listed in
`verification.md`). PS-B1 to PS-B3.

### T9: the bounded search (M)
The fixed scale and the backtracking of design §4; `damp_update` removed. Cases (h) and (i) end as T1's reference says:
an orbit within tolerance or a refusal naming the unknown. **Gate**: Run solver; Run closure. PS-C1 to PS-C3.

### T10: rule 4 rewritten (S)
`docs/spec` §16.3 rule 4 as the four kinds; the one-rate text and `check_past_repeats` go; `E0513`'s row; `GAPS.md` H15
and H27 closed. **Gate**: the documentation guard; Run closure. PS-B4.

## Phase 3: the start state

### T11: out of a run, into a run (M)
`RunOutcome::period_state`, `RequestOptions::period_start`, the refusal of PS-D2; a batch's reference point (PS-D3).
In `pss_closure`: case (j) started from its own orbit takes one shot; a sweep of three points gives the same tables with
one thread and with three. **Gate**: Run closure; `cargo test -p piperine-api --test session` (the request tests).

### T12: the command and Python (S)
`--period-state-out`, `--period-state`; `Outcome.period_state` and `period_start=`; `host_surface.tsv`.
**Gate**: `cargo test -p piperine-cli`; the Python files named.

## Phase 4

### T13: the Book and the specification's other places (S; Fable writes, the user reviews the Book change)
The Book's PSS section: what a period's state is, the three refusals a person can meet and what each asks of them, the
start state. Part VIII's run keys. Artifacts republished.

### T14: verification and the full gate (the Verifier)
One check for each requirement against its case; the full gate once.
