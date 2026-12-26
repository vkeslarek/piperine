# Loop Stability Specification

**Approved**: not yet. The questions below are open; nothing here is decided until the user answers them.

Is this loop stable everywhere it can go? The loop gain of `loop-gain` at many operating points, the spread of those
points around the critical point, a class for each, and a generated transient that tries to provoke the oscillation at
the suspects. Second of two deliveries and last in the queue, after `loop-gain`.

**Written against** `origin/all-join-round-5` at `46aa42f21` and `.specs/features/loop-gain/`. Source:
`/var/tmp/spec-closure/loop-stability-idea.md` (user, 2026-12-25). No tasks yet (user: the breakdown is written when
the feature is about to start and every question is answered).

## Questions for the user

Every row is the user's to answer. The recommendation is option (a) in each; this file and `design.md` are written on
the recommendations. Q1 to Q12 of `loop-gain` are not repeated; Q4 there (a thin margin fails) shapes LST-05 here.

| # | Question | Options, recommendation first | Consequence of each | Changes |
| - | -------- | ----------------------------- | ------------------- | ------- |
| S1 | What does the user ask for? | **(a)** nothing new to name: a `loop` run with the existing `sweeps` (or `mc`) key is the grid, and two more keys of the `loop` run, `instants` and `burst`, add the visited points and the generated transient. (b) a new `analysis = "stability"`. (c) a new command `piperine stability` | (a) no second batch engine and no second analysis; every key already has its flag rule. (b) a run that is really a batch hidden in an analysis. (c) a third way to start runs | LST-01, LST-03, LST-06 |
| S2 | Temperature in the grid. A sweep axis names a param, and `temp` is a session option, not a param | **(a)** a sweep axis may name the option `temp` (`{ option = "temp", values = [...] }`). (b) the grid has no temperature until someone asks | (a) touches `SweepAxis` and `BatchPoint`, which belong to `sweeps-montecarlo-optimization`: one new axis kind, useful to every analysis. (b) the idea's "load, supply, temperature and corner" loses one of its four | LST-02 |
| S3 | Does the generated transient run by itself on suspects? | **(a)** only when the `burst` key is given; then on every point that is not "clear". (b) by itself on every suspect of any `loop` batch. (c) when asked, on every point | (a) a batch costs what it shows; the report says which suspects were not tried. (b) a sweep can cost many transients nobody asked for. (c) the most evidence and the most time | LST-06 |
| S4 | Which instants of the transient are frozen? | **(a)** the user gives a window and a count, `instants = { from, to, count }`, over the bench's own transient (its load step is the bench's source). (b) the tool picks them (largest excursion of the watched node). (c) explicit times only | (a) simple and reproducible; the user must know where the step is. (b) no key to tune, but a rule that will surprise on some bench. (c) most typing | LST-03 |
| S5 | What can an instant of a transient decide? | **(a)** suspicion only: a warning record, never a check, whatever its margins or its roots say. (b) an unstable instant fails the run | (a) follows from what an instant is (no equilibrium); a bench cannot fail on one. (b) fails benches for a loop that is fine: frozen-time roots do not decide the stability of a moving circuit | LST-04 |
| S6 | How does the burst enter the circuit? | **(a)** through the probe: `LoopProbe` gets three params (`amplitude`, `frequency`, `start`) and its source becomes `amplitude·sin(2π·frequency·(now() - start))`; the host sets them by name on the instance the `probe` key names, so any module with those params works. (b) the user writes a source of their own and names its params in the `burst` key | (a) no line of MSL beyond the probe; the host knows three param names of a std module. (b) no name known to the host; more to write and to get wrong | LST-06 |
| S7 | The amplitudes of the burst | **(a)** the user's list, required with `burst`: only the user knows the largest realistic one. (b) a default ladder from 1 mV by factors of 3 up to a `max` the user gives | (a) nothing guessed. (b) one number instead of a list | LST-06 |
| S8 | When does a burst count as "sustained"? | **(a)** when the amplitude falls, per cycle, by no more than ten times what the integrator itself removes at the step the run is forced to (4.6e-4 per cycle at 50 points per period). (b) when it has not fallen to a tenth within the watched cycles | (a) fails only what cannot be told from a real oscillation; a slowly decaying ring passes and is reported with its decrement. (b) also fails a high-Q ring that does decay | LST-07 |
| S9 | What can the generated transient change in the verdict? | **(a)** it can only add a failure: a sustained burst fails the check `survives`; a burst that decays clears a suspicion in the report but never a failed limit. (b) a decaying burst also clears a failed limit | (a) the transient is evidence against, never for: it tries a few amplitudes at one frequency. (b) a bench passes a 10 degree margin because four bursts decayed | LST-05, LST-07 |
| S10 | Where is the spread shown? | **(a)** `plot` on a swept `loop` run draws the spread (one mark per point, numbered); the same data is a table, on the terminal and in `csv`; a mark's Bode plot and budget are that point's own run. (b) a self-contained HTML report with a page per mark | (a) the existing plot and table paths; "each mark leads to its Bode plot" becomes "each mark has a number and its row gives the params to rerun". (b) the drill-down of the idea, and a report generator this project does not have | LST-02 |
| S11 | Is the load-step check (an oscillation at a frequency the small signal did not predict) in this delivery? | **(a)** yes, as the last story: with `instants` given, the tail of the bench's own transient is judged for a sustained oscillation. (b) later | (a) the idea names it; it is cheap once the transient runs. (b) the delivery ends at the burst | LST-09 |
| S12 | A Monte Carlo run over a `loop` request: does the spread take its draws? | **(a)** yes: the spread reads points of any batch. (b) sweeps only | (a) costs nothing (one sink for both); (b) a yield with no picture | LST-02 |

## Problem Statement

A loop that is stable at the nominal operating point can oscillate at another load, supply, temperature or corner, and
a disturbance moves the operating point too. `loop-gain` answers for one point. The designer still has to run it
across the corners by hand, find the bad ones in a pile of tables, guess whether a thin margin matters, and write a
transient to find out.

## Goals

- [ ] One request gives the loop gain at every point of a grid and at chosen instants of a transient, and one table and one picture show which points are near the critical point.
- [ ] Each point has a class that follows from stated rules, and the class of a point the circuit only passes through never passes or fails a bench.
- [ ] On request, each suspect is tried with a burst that is removed, at growing amplitudes, and the result is a readable figure ("survives 300 mV at 80 kHz").
- [ ] The whole is a check: `piperine test` fails where the loop is unstable or oscillates.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| The loop gain itself, its margins, budget, refusal and confirmation | `loop-gain` |
| A margin for a clocked or switched loop | `loop-gain`, "The buck, later". Such a loop has LST-08 only |
| A proof of large-signal stability | No finite set of points and bursts is one. The report says so (LST-10) |
| Process corners from a foundry file, correlated draws | Out of scope of `sweeps-montecarlo-optimization` too; a corner is a `values` axis over a param |
| Starting a point's operating point from its neighbour's | `pss-improvements` (idea) |
| An interactive report | S10 |
| Gradient search over a margin | refused for every small-signal analysis |

---

## Assumptions & Open Questions

Defaults of the planner; none is the user's decision.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| A point's mark | `T` at the frequency of `min abs(1 + T)`: x its phase, y its magnitude in decibels | The idea; `LoopReport.at_distance` | n - planner |
| Keep-out zone | The curve `abs(1 + T) = distance limit` drawn in the same plane, around (-180 degrees, 0 dB) | The limit itself, not a picture of it | n - planner |
| Colour | By the axis the key `colour` names; the first axis without it | The idea | n - planner |
| Classes | `fail` (a failed check at the operating point), `suspect` (one or more suspicions), `clear` | Three, as the idea's table has after S5 and Q4 | n - planner |
| Suspicions | `conditionally stable`, `unconfirmed`, `under a limit at an instant`, `unstable at an instant` | The rows of the idea's table that are warnings | n - planner |
| Conditionally stable | The phase of `T` passes an odd multiple of 180 degrees at a frequency where `abs(T)` is above 1, and the loop is stable | The idea | n - planner |
| Burst | `cycles` default 10; begins at a whole number of periods; watched for `watch_cycles` default 20 after its removal | The idea ("about 10 cycles") | n - planner |
| Burst frequency | That of the mark (`min abs(1 + T)`); `burst.frequency` overrides it and is required where `loop-gain` refused the loop | The suspect frequency of the idea | n - planner |
| Step of the burst run | `max_step` and `print_step` forced to the period over `points_per_period`, default 50 | The idea; the integrator's loss is known at that step | n - planner |
| Response | The watched node of the run with the burst less the same run without it, sample by sample | A suspect at an instant is moving; only the difference is the burst's doing | n - planner |
| Watched node | The probe's first terminal; the key `watch` names another | It is on the loop by construction | n - planner |
| Tolerance of the burst run | The run's own `reltol`, tightened to a constant fixed when the nonlinear tank of LST-07 is measured | Newton's error per step is bounded by `reltol`, which at 1e-3 is above the integrator's loss | n - planner |
| New tolerances | `ToleranceContract::INTEGRATOR_LOSS` for the tank cases; no literal bound in a test | The contract is the only place | n - planner |
| Codes | New `W05nn` warnings for the suspicions; `P0010` for the keys | The existing split | n - planner |

**Open questions:** S1 to S12 above. None is decided.

**Implicit-requirement dimensions.** Input validation: LST-01 AC 3, LST-03 AC 4, LST-06 AC 5. Failure states: LST-02 AC 5 (a point that fails is a row, and the batch goes on). Idempotency: LST-02 AC 6 (the same request gives the same report whatever `jobs` is). Auth and rate limits: N/A, local tool. Concurrency: N/A beyond the batch runner's own. Data lifecycle: N/A because a report keeps figures, not tables. Observability: LST-10. External dependency: N/A, no oracle of this feature is ngspice. State transitions: LST-03 AC 3 (the transient is as it was after each frozen instant).

---

## User Stories

### P1: The loop at every point of a grid ⭐ MVP

**User Story**: As a designer, I want the loop gain at every load, supply, temperature and corner in one request, so that I see where it is worst.

**Why P1**: The reason the feature exists.

**LST-01** (the grid)

1. WHEN a `loop` request has the key `sweeps` THEN the system SHALL run it as `Batch::Sweep` runs any analysis, with no code in the batch that names the analysis.
2. WHEN that batch ends THEN `BatchReport::passed` SHALL be false when any point's `Verdict` did not pass.
3. IF a `loop` request has `optimize` together with `instants` or `burst` THEN the system SHALL refuse it with `P0010`.

**LST-02** (the spread)

1. WHEN a batch of `loop` runs ends THEN the system SHALL give a spread table with one row per point holding its index, the value of each axis, its kind (`rest` or `instant` with the time), the frequency, gain in decibels and phase in degrees of its mark, its phase margin, gain margin and `min abs(1 + T)`, its class, its suspicions and the budget row with the largest lag.
2. WHEN the request gives `plot` THEN the system SHALL draw one numbered mark per row at (phase, gain), the critical point, the keep-out curve, and the marks coloured by one axis.
3. WHERE a sweep axis names the option `temp` (S2) each point SHALL run with that temperature, and the axis SHALL be a column like any other.
4. WHEN the batch is a Monte Carlo run THEN the spread SHALL hold one row per draw.
5. IF a point fails to run THEN its row SHALL hold its failure's code in place of its figures, and the batch SHALL go on.
6. The spread of a request SHALL be the same, row for row, with `jobs = 1` and with `jobs = 8`.
7. WHEN an LDO fixture whose margin is under the limit only at its lightest load is swept over its load THEN the spread SHALL class that point `fail` and every other `clear`, and that row SHALL name the block with the largest lag.

**Independent Test**: `cargo test -p piperine-api --test host loop_spread`.

---

### P1: Classes ⭐ MVP

**User Story**: As a designer, I want each point classed by stated rules, so that I know which ones to look at.

**LST-05** (the rules)

1. WHEN a point at rest has a failed `stable` or `margins` check THEN its class SHALL be `fail`.
2. WHEN a point at rest passes its checks and is conditionally stable THEN its class SHALL be `suspect` and the system SHALL write a warning record on `sim` under the probe's path.
3. WHEN a point at rest passes its checks and its verdict is unconfirmed THEN its class SHALL be `suspect`.
4. WHEN a point at rest passes its checks and has no suspicion THEN its class SHALL be `clear`.
5. WHEN a conditionally stable loop with a saturating stage runs THEN its class SHALL be `suspect` and its `margins` and `stable` checks SHALL pass.

**Independent Test**: `cargo test -p piperine-api --test host loop_classes`.

---

### P2: The points the circuit passes through

**User Story**: As a designer, I want the loop gain at instants of a load step, so that I see the points the circuit really visits.

**Why P2**: The grid is where the circuit rests; a step takes it elsewhere.

**LST-03** (frozen instants)

1. WHERE a `loop` run gives `instants = { from, to, count }` the system SHALL, after the analysis at the operating point, run the bench's transient and compute the loop gain at `count` instants spaced evenly from `from` to `to`, each linearized at the transient's solution there (§16.4 rule 2).
2. WHEN that run completes THEN the outcome SHALL hold one loop report per instant with its time, and the spread SHALL hold one row of kind `instant` for each.
3. WHEN the loop gain at an instant has been computed THEN the transient SHALL go on as if it had not been (§16.4 rule 3).
4. IF `from` is not below `to`, `from` is negative or `count` is 0 THEN the system SHALL refuse the run with `P0010`.
5. The system SHALL compute neither roots nor a root count at an instant.

**LST-04** (an instant decides nothing)

1. The system SHALL write no `checks` record for an instant.
2. WHEN an instant's margins are under a limit, or `T` at an instant encircles the critical point, THEN its class SHALL be `suspect`, and the system SHALL write a warning record on `sim` holding the time and the figures.
3. WHEN every instant has margins above the limits THEN each SHALL be classed `clear`, and the report SHALL say that this does not show large-signal stability.

**Independent Test**: `cargo test -p piperine-api --test host loop_instants`.

---

### P2: The generated transient

**User Story**: As a designer, I want the tool to try to make a suspect oscillate, so that I know whether a thin margin matters at real amplitudes.

**Why P2**: The small signal says "near"; only the large signal says "does".

**LST-06** (the burst)

1. WHERE a `loop` run gives `burst = { amplitudes, .. }` the system SHALL, for each point whose class is not `clear`, run for each amplitude in rising order a transient in which the probe's source is a sine of that amplitude at the suspect frequency for `cycles` whole periods and 0 before and after.
2. The burst SHALL begin and end at a zero of its sine.
3. WHILE a burst run is stepped the largest step SHALL be the period over `points_per_period`.
4. WHEN an amplitude is found sustained THEN the system SHALL try no larger one at that point.
5. IF `amplitudes` is empty, not rising, or holds a value that is not positive and finite, or the instance `probe` names lacks a param the burst sets, THEN the system SHALL refuse the run with `P0010`, naming the key or the param.
6. WHEN a `LoopProbe` has `amplitude = 0` THEN every analysis SHALL give the results `loop-gain` LGN-03 AC 4 states.

**LST-07** (decays or not)

1. WHEN the response's amplitude per cycle, over the watched cycles after the burst is removed, falls by more than the band (S8) per cycle THEN the amplitude SHALL be reported as survived, with its measured decrement per cycle.
2. WHEN it does not THEN the amplitude SHALL be reported as sustained, and the system SHALL write a `require` record `survives` with `pass = false`, whose message holds the amplitude and the frequency.
3. WHEN every amplitude of a point is survived THEN the system SHALL write `survives` with `pass = true`, and the report SHALL read "survives <largest amplitude> at <frequency>".
4. WHEN the response after removal oscillates at a frequency that the forced step resolves with fewer than 10 points per period THEN the amplitude SHALL be reported as undecided and the system SHALL write a warning, not a check.
5. WHEN a lossless LC tank is rung at 50 points per period THEN its amplitude SHALL fall per cycle by no more than the integrator's own loss at that step, `1 - abs(R(j·2π/50))^50 = 4.58e-5` with `R` the stability function of TR-BDF2 at `TrBdf2::GAMMA`, under `INTEGRATOR_LOSS`.
6. WHEN a lossless tank with a capacitance that depends on its voltage is rung at 50 points per period under the burst run's tolerances THEN its energy per cycle SHALL fall by less than the band.
7. WHEN the conditionally stable fixture of LST-05 AC 5 is given a ladder of amplitudes THEN the small ones SHALL be survived and one SHALL be sustained.
8. WHEN a `K / (1 + s/p)^3` loop with `K` just above 8 is burst THEN the smallest amplitude SHALL be sustained.

**LST-08** (a loop the small signal refused)

1. WHERE `loop-gain` refuses a loop (LGN-04) and the run gives `burst` with `burst.frequency` THEN the system SHALL run the bursts at that frequency and write `survives`, and SHALL give no margin.
2. IF such a run gives `burst` without `burst.frequency` THEN the system SHALL refuse it, naming the key.

**Independent Test**: `cargo test -p piperine-api --test host loop_burst`; `cargo test -p piperine-analog-solver integrator_loss`.

---

### P3: The load step itself

**LST-09**

1. WHERE a `loop` run gives `instants` THEN the system SHALL judge the watched node over the last third of the bench's transient, and WHEN its peak-to-peak there is not below that of the third before it and is above the run's voltage tolerance THEN the system SHALL write a `require` record `settles` with `pass = false`, whose message holds the frequency found from the zero crossings.

### P2: The report states its limits

**LST-10**

1. WHEN a spread is printed THEN it SHALL say that points at rest were judged, that instants only raise suspicion, and that neither shows stability under a large signal.
2. WHEN bursts ran THEN the report SHALL say at which amplitudes and frequency, that the integrator removes at most the stated share per cycle at that step, and that an oscillation at another frequency may not have been excited.
3. WHEN suspects were not tried because `burst` was not given THEN the report SHALL list them.
4. The report SHALL carry every limit `loop-gain` states for a point (LGN-10).

### P3: Documents

**LST-11**

1. The system SHALL carry the amendments of this feature in `docs/spec/` (the keys, the option axis, the warnings) and a Book section whose listings are rows of `tests/book/inventory.tsv`.

---

## Edge Cases

- IF the transient of `instants` fails or a model writes `finish` before an instant THEN the system SHALL give the instants reached and say which were not.
- IF a design has an `extern "cosim"` module THEN a `loop` run at an instant SHALL still run (it runs no reaction, as `Ac` at an instant does not), and a batch SHALL run one point at a time as every batch of such a design does.
- WHEN a point's loop gain is refused (LGN-04) and no `burst.frequency` is given THEN its row SHALL hold the refusal's code.
- WHEN a batch has no suspect and `burst` is given THEN no transient SHALL run and the report SHALL say so.
- IF the reference run and the burst run do not give the same sample times THEN the system SHALL fail the point naming the first time that differs, not interpolate.

---

## Limits the report states

Printed, not only written here (LST-10): a frozen instant is no equilibrium; stable at every point and every instant
is no proof; a burst tries the amplitudes and the one frequency given; the integrator's own loss at the forced step and
the band derived from it; the suspects that were not tried; and, per point, everything `loop-gain` states.

## What the decay test assumes

1. Every step is at most the period over 50: `max_step` forces it, and the step control can only go below.
2. The loss figure is the amplification of the test equation `y' = jω·y` by TR-BDF2 with `γ = 2 - sqrt(2)`: 4.58e-5 of the amplitude per cycle at 50 points per period, 5.7e-6 at 100, 7.0e-4 at 20 (it falls with the cube of the points). The scheme is L-stable, so the integrator never adds amplitude: what is sustained is the circuit's.
3. An oscillation at `m` times the suspect frequency is damped as at `50/m` points, so the band is taken at the frequency measured in the tail, and under 10 points the result is "undecided".
4. Newton's error per step is bounded by `reltol`, not by the integrator's loss. It has no sign, but at 1e-3 it is larger than the band, so the burst run tightens it (LST-07 AC 6 holds the number).
5. The figure is for smooth steps. A jump solve (a discrete change the loop reads) is outside it.

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| LST-01 | P1: the grid | Design | Pending |
| LST-02 | P1: the grid | Design | Pending |
| LST-03 | P2: instants | Design | Pending |
| LST-04 | P2: instants | Design | Pending |
| LST-05 | P1: classes | Design | Pending |
| LST-06 | P2: the burst | Design | Pending |
| LST-07 | P2: the burst | Design | Pending |
| LST-08 | P2: the burst | Design | Pending |
| LST-09 | P3: the load step | Design | Pending |
| LST-10 | P2: limits | Design | Pending |
| LST-11 | P3: documents | Design | Pending |

**Coverage:** 11 total, 0 mapped to tasks (no tasks yet, by the user's instruction).

## Dependencies

| Depends on | For |
| ---------- | --- |
| `loop-gain`, merged | `RequestAnalysis::Loop`, `LoopReport`, the checks, `LoopProbe` |
| `sweeps-montecarlo-optimization` and `host-iii` on `main` | `Batch`, `BatchSink`, `PointResult`; the timed `set`; the analysis at an instant (`LiveTransient::analyze`) |

## Sources

- `/var/tmp/spec-closure/loop-stability-idea.md` (user, 2026-12-25); the coordinator's ten review points.
- `docs/spec/part_v_execution.md` §16.4 (an analysis at a transient's last instant), §17.2; `part_viii_host.md` §23.1.
- `crates/piperine-api/src/{batch.rs,batch/point.rs,batch/sweep.rs,session/last_instant.rs,session/live.rs,session/host.rs}`; `crates/piperine-solver/src/analyses/last_instant.rs`; `crates/piperine-analog-solver/src/math/integration.rs` (`TrBdf2::GAMMA`).

## Success Criteria

- [ ] The LDO fixture's light-load corner is the one mark inside the keep-out curve, and its row names the block.
- [ ] The conditionally stable fixture passes its small-signal checks, is classed suspect, and oscillates at a large burst.
- [ ] A lossless tank keeps its amplitude to the integrator's stated loss.
- [ ] No file of `piperine-api/src/batch/` learns the word "loop" (the option axis of S2 is its one change).
