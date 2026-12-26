# Loop Gain Specification

**Approved**: not yet. The questions below are open; nothing here is decided until the user answers them.

Loop gain, margins and phase budget of one feedback loop at one operating point, as a host analysis. First of two
deliveries; `loop-stability` (many operating points, spread, classification, generated transient) builds on it.
Both sit at the end of the queue, so this text reuses what is on `origin/all-join-round-5` (host analyses, batches,
gradients) and adds no second way to do what those already do.

**Written against** `origin/all-join-round-5` at `46aa42f21`. Source: `/var/tmp/spec-closure/loop-stability-idea.md`
(user, 2026-12-25), whose names and syntax were illustrations. No tasks yet (user: the breakdown is written when the
feature is about to start and every question is answered).

## Questions for the user

Every row is the user's to answer. The recommendation is option (a) in each; the rest of this file and `design.md` are
written on the recommendations, and an answer other than (a) changes the criteria named in the last column.

| # | Question | Options, recommendation first | Consequence of each | Changes |
| - | -------- | ----------------------------- | ------------------- | ------- |
| Q1 | How is the loop marked? | **(a)** an instance of a library module, `std::stability::LoopProbe` (a 0 V potential source), placed in series where the loop is probed; the run key `probe` names the instance. Any instance with one potential source of its own qualifies, as `input` of `tf` does. (b) as (a), and with no `probe` key the design's only `LoopProbe` is taken. (c) an attribute on a net. (d) a run key naming two nodes | (a) no compiler or host knowledge of a std name; one key more to type. (b) saves the key; the host then knows a std module by name. (c) contradicts "attributes are pure marks for plugins" and needs a compiler case to break the net. (d) cannot work: a series break needs a branch unknown, which only an authored instance gives after compilation | LGN-01, LGN-02 |
| Q2 | What is the analysis called? | **(a)** `analysis = "loop"`. (b) `"stb"` (the name other tools use) | (a) says what it computes; (b) is familiar to users of those tools and opaque to the others | LGN-01 |
| Q3 | Default limits | **(a)** phase margin 45 degrees and `min abs(1 + T)` 0.5; no gain-margin limit unless `gain_margin` is given (0.5 already implies a gain margin of 6 dB and a phase margin of 29 degrees). (b) 60 degrees and 0.5. (c) no default: the analysis only reports unless a limit is given | (a) fails loops most designers would rework; (b) stricter; (c) a bench with no limit key never fails for a thin margin | LGN-07 |
| Q4 | A loop that is stable but under a limit, at the operating point: fail or warn? | **(a)** the `require` fails (a limit is a limit). (b) a warning only, as the idea's table has it, failing only when the generated transient of `loop-stability` oscillates | (a) a bench fails without the transient, which runs only when asked; (b) without the transient nothing but a true instability ever fails | LGN-07, LST-05 |
| Q5 | How do the figures and the verdict reach `piperine test`, a sweep, a Monte Carlo run and an optimization? | **(a)** the analysis writes records of the stream `checks` under the probe's instance path: a `target` per margin and a `require` per verdict. `Verdict`, `Sweep`, `MonteCarlo` and `Optimize` read them as they read a model's, unchanged. Needs an amendment of §19 rules 14 and 15 (today only `finish`, `check` and the simulator's `sim` records are written outside a model). (b) a result type of its own, judged by new code in each batch. (c) functions a bench calls in a reaction (`require(phase_margin(probe) > 45)`) | (a) no new verdict machinery; one spec amendment. (b) four places learn a second kind of check. (c) not possible today: no reaction runs after a small-signal sweep (§16.2) | LGN-07, LGN-08 |
| Q6 | A loop whose return path passes through the discrete side (a carrier `analog` reads, written from a reaction or a crossing that reads the loop) | **(a)** refused by name, whatever drives the carrier, unless the run key `constant` lists every such carrier: then the run goes on and the report says which carriers were held. (b) refused only when the carrier's fan-in holds a time event (`at`, `every`, `after`), found by a heuristic. (c) refused always, with no key | (a) a clocked or hysteretic loop never gets a margin by accident, and an under-voltage lockout fed from the output costs one key. (b) the ABI has no conclusive mark of a time-driven reaction, so some clocked loops would pass. (c) every LDO with a lockout is refused | LGN-04 |
| Q7 | The phase budget does not close on `T` by itself (the product of the node ratios is the voltage-injection ratio, not Tian's `T`). How is it closed? | **(a)** one more row, "probe-point loading", holding `T` over that ratio: the rows then sum to the phase of `T` exactly. (b) the budget is refused when that row is not small. (c) the ratios are taken under a mixture of the two injections chosen so that they close with no extra row | (a) always closes; the row also tells the user the probe is badly placed. (b) no budget exactly where a probe is hard to place. (c) closes, but each block is measured under a stimulus that changes with frequency and has no reading | LGN-06 |
| Q8 | What confirms the verdict when a `delay` is on the loop, where poles are refused today? | **(a)** a count of right-half-plane roots by the argument principle on `det Y(jw) / det Y0(jw)`, `Y0` being the system with the delay entries removed (its roots are the existing pencil's). One more factorization per frequency. A `convolve` on the loop stays unconfirmed. (b) no confirmation: the verdict with a delay is always "unconfirmed". (c) the delay replaced by a rational approximation for the poles | (a) a confirmed verdict for the commonest case (a dead time); about twice the solves. (b) cheapest; a delayed loop can never pass confirmed. (c) the poles of another circuit | LGN-09 |
| Q9 | A verdict that could not be confirmed (Q8, or the probes of the affine guard failed) | **(a)** a warning record (`sim`, a new `W05nn`) and no `stable` check: the margins still judge. (b) the `stable` check fails | (a) such a loop passes a bench on its margins, with the warning shown; (b) every loop with a `convolve` fails | LGN-09 |
| Q10 | May a margin be an optimization objective from this delivery? | **(a)** yes, with the default search (`nelder-mead`), through the `target` records of Q5; `method = "gradient"` stays refused with `P0010`, as for every small-signal analysis (`RequestAnalysis::GIVE_GRADIENTS`). (b) not in this delivery | (a) costs nothing beyond Q5 and one acceptance case; (b) the records exist but no case proves the use | LGN-08 |
| Q11 | Several loops in one run? | **(a)** one probe per run; another loop is another run, and every loop but the probed one stays closed. (b) a list of probes | (a) one table, one verdict; (b) a table per probe, and `RunOutcome` holds a list | LGN-01 |
| Q12 | The spec amendments (§16.3, §19, §22, §23, Appendix C, the new codes) and a Book chapter are part of this feature | **(a)** yes, both, the Book by Fable with the user's review before merge. (b) spec only; the Book later | (a) the usual rule (code follows the spec; the Book review gate); (b) a feature with no didactic text | LGN-12 |

## Problem Statement

A designer of a regulator or an amplifier has no way to ask Piperine whether a loop is stable. `ac`, `pz` and `tf`
exist, but a loop gain needs the loop broken without moving its operating point and without ignoring the impedances at
the break, which by hand means two AC runs and a formula. Nothing reports a margin, nothing says which block spends the
phase, and nothing stops a user from reading a margin off a loop that an AC sweep cannot see (one closed through a
clocked controller).

## Goals

- [ ] One run gives `T(jw)` of a probed loop with the loop closed, by voltage and current injection combined (Tian et al., 2001), and its phase margin, gain margin and `min abs(1 + T)`.
- [ ] The run says which block of the loop spends the phase, in rows that sum to the phase of `T` exactly.
- [ ] A loop an AC sweep cannot judge is refused by name, never given a margin.
- [ ] The margins are checks like any other: `piperine test`, a sweep, a Monte Carlo run and an optimization read them with no code of their own.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Many operating points, the spread graph, the classification of suspects, the generated transient | `loop-stability`, the second delivery |
| A loop closed through a clocked or switched block (**the buck of `examples/buck` is one**) | An ordinary sweep holds every discrete carrier constant (§16.2). It needs the loop gain around the periodic steady state: see "The buck, later" |
| Gradients of a margin, `method = "gradient"` on a `loop` run | Refused today for every small-signal analysis (`gradients` R5: second derivatives of the devices) |
| Several probes in one run, a loop-gain matrix of coupled loops | Q11; a margin belongs to the probed loop with the others closed |
| A probe inserted by the host into a compiled design | A break needs a branch unknown; the design is compiled once |
| `analysis = "loop"` at the last instant of a transient | `loop-stability` (LST-03) |
| An interactive viewer | After the core, as every GUI |

### The buck, later

The refusal excludes the project's main example. What would serve it is a later extension of `periodic-small-signal`
(which lists "periodic stability" out of scope), not of this feature: the two injections of LGN-03 given as the stimuli
of a `pac` run around the `pss` orbit, and `T` formed from sideband 0 of the probe's potential and flow. That is exact
when the loop filters the other sidebands at the probe (the LC of a converter does) and approximate otherwise, which
that feature must state. It needs PER-01 (PAC), PER-05 (a moving event: the gain of the PWM) and `GAPS.md` H15 closed
(a `pss` whose `D2A` is driven by a discrete clock does not close today). Until then the buck has only the generated
transient of `loop-stability`, with the frequency given by the user (LST-08).

---

## Assumptions & Open Questions

Defaults of the planner. None is the user's decision; each is corrected at task time if the code says otherwise.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Definition of `T` | With the circuit seen from the probe's two terminals as a two-port `Y` (flows into the circuit), `T = (Y12 + Y21) / (Y11 + Y22)`. It is Tian's loop gain; checked numerically against the published closed form on random two-ports | Independent of the probe's orientation; equals `A·Zr/(Zs + Zr)` for a one-way loop | n - planner |
| Convention | Negative feedback, critical point `T = -1`; phase margin `180 + arg T` at `abs(T) = 1`, gain margin `-20·log10 abs(T)` where `arg T` reaches -180 | The idea | n - planner |
| Several crossings | The worst margin of each kind is reported and judged; every crossing is listed | The idea | n - planner |
| Keys | `probe`, the `ac` grid keys (`from`, `to`, `per_decade` or `points`), `path` (ordered nodes, optional), `phase_margin`, `distance`, `gain_margin` (limits), `constant` (Q6); each with its flag | MD-65: every option is a key with its flag | n - planner |
| Names of the checks | targets `phase_margin`, `gain_margin`, `distance`; requires `margins`, `stable` | Short; under the probe's path they read `Top.probe.phase_margin` | n - planner |
| A target's margin | The relative excess over its limit, `(value - limit) / limit` | `Combine::WorstMargin` compares margins of several targets; degrees and a distance do not compare | n - planner |
| Crossover frequency | Found by more solves between two grid points until the frequency moves by less than a fixed relative step, never interpolated | A margin must not depend on `per_decade` | n - planner |
| The table of the run | One row per frequency: `freq`, `mag(T)`, `phase(T)`; `plot` draws it as `ac` draws a phasor | `ResultAxis::Frequency` and the plot exist | n - planner |
| Where the rest goes | `RunOutcome.loop_gain`, as `noise` puts its totals in `RunOutcome.noise` | One outcome of a run (`host-analyses`) | n - planner |
| Bypass test of the budget | A node of `path` is on the only path when the loop gain with that node held at zero is under a fixed fraction of `abs(T)` at crossover | The matrix pattern cannot tell: a resistor couples both ways | n - planner |
| New tolerances | `ToleranceContract::LOOP_MARGIN` (degrees and decibels of a margin against a closed form) with its rationale; `T` itself is held by `AC_MAGNITUDE`, `AC_PHASE`, poles by `PZ_ROOT` | No tolerance outside the contract; no existing constant moves | n - planner |
| Codes | A new `E05nn` for the refusals of LGN-04 and a new `W05nn` for LGN-09 (`E0513` and `W0502` are the next free); key faults are `P0010`, names not in the design `E0801` | The existing split | n - planner |
| Python | The key set and `RunOutcome.loop_gain` reach `piperine-python` through `host_surface.tsv` | The Python host is held to the Rust host | n - planner |

**Open questions:** Q1 to Q12 above. None is decided.

**Implicit-requirement dimensions.** Input validation: LGN-02. Failure states: LGN-04, LGN-05 AC 4, LGN-09. Idempotency: N/A because a run is one run. Auth and rate limits: N/A, local tool. Concurrency: N/A, a point of a batch is a session of its own. Data lifecycle: N/A because the result is a table and an outcome. Observability: LGN-10 (the limits printed). External dependency: LGN-11 AC 3 (ngspice absent fails the parity target, as every other). State transitions: N/A, no state survives the run.

---

## User Stories

### P1: The loop gain of a probed loop ⭐ MVP

**User Story**: As a designer of a regulator, I want `T(jw)` of my loop with the loop closed, so that I read its margins without opening it by hand.

**Why P1**: Everything else reads `T`.

**LGN-01** (the run)

1. WHEN a run gives `analysis = "loop"` with `probe` and the `ac` grid keys THEN the system SHALL solve the operating point with the loop closed and give a table with one row per frequency holding `freq`, the magnitude of `T` and the phase of `T` in degrees, unwrapped along the sweep.
2. The system SHALL leave the design's own `ac_stim` out of the right side of a `loop` run.
3. WHILE the sweep of a `loop` run is linearized the model SHALL read `analysis(Analysis::Ac)` true.
4. WHEN the run gives `plot` THEN the system SHALL draw the magnitude and the phase of `T` against frequency.

**LGN-02** (the keys)

1. IF `probe` names no instance of the design THEN the system SHALL refuse the run with `E0801` before anything compiles.
2. IF the instance `probe` names has no potential source of its own, or several, THEN the system SHALL refuse the run with `E0801`, saying how many it has.
3. IF a node of `path` is not in the design THEN the system SHALL refuse the run with `E0801`, naming it.
4. IF `path` is given and its first and last nodes are not the two terminals of the probe THEN the system SHALL refuse the run with `P0010`, naming both terminals.
5. IF a `loop` run gives `print`, `gradients` or `raw` THEN the system SHALL refuse it with `P0010`, as `pz` does.
6. IF a limit key is not finite, or `phase_margin` is outside 0 to 180, or `distance` is outside 0 to 1, THEN the system SHALL refuse the run with `P0010`.

**LGN-03** (the method)

1. The system SHALL compute `T` at each frequency from two right sides on one matrix: a unit potential in series at the probe, and a unit flow into one terminal of the probe.
2. WHEN the probe is turned around (its two terminals exchanged) THEN `T` SHALL be the same under `AC_MAGNITUDE` and `AC_PHASE`.
3. WHEN one single-path loop is probed at two places along that path THEN the two runs SHALL give the same `T` under `AC_MAGNITUDE` and `AC_PHASE`.
4. WHEN a `LoopProbe` is placed in a design THEN every analysis but `loop` SHALL give the results of the design with a wire in its place, to the last bit of each table cell that is not the probe's own flow.

**Independent Test**: `cargo test -p piperine-api --test analyses loop_gain`; the three-pole fixture run by `piperine run`.

---

### P1: A loop the sweep cannot see is refused ⭐ MVP

**User Story**: As a designer of a converter, I want to be told that my loop cannot be judged this way, so that I never read a margin that means nothing.

**Why P1**: Fail loud. A wrong margin is worse than none.

**LGN-04** (the discrete return path)

1. IF a discrete carrier that `analog` reads is written, through any chain of reactions and definitions, from a reaction or a crossing that reads an unknown of the probe's analog region, and an equation that reads the carrier is in that region, THEN the system SHALL refuse the run, naming the carrier, the instance that writes it and the instance whose `analog` reads it.
2. WHERE the run key `constant` lists every carrier of criterion 1 the system SHALL run, and the report SHALL list those carriers under "held constant".
3. IF `constant` names a carrier that is not one of criterion 1 THEN the system SHALL refuse the run with `P0010`, naming it.
4. WHEN the buck of `examples/buck` is given a probe in its feedback and runs `loop` THEN the system SHALL refuse it under criterion 1, naming the carrier the DPWM drives.
5. WHEN a loop has an analog path and a discrete path side by side (an error amplifier, and a comparator on the output that switches a second pass device) THEN the system SHALL refuse it under criterion 1 as it refuses a loop that is discrete throughout.

The **probe's analog region** is every unknown that the matrix pattern at the operating point ties to a terminal of the probe, in either direction.

**Independent Test**: `cargo test -p piperine-api --test analyses loop_refusals`.

---

### P1: Margins ⭐ MVP

**User Story**: As a designer, I want the margins and the frequency of each, so that I know how far the loop is from oscillating.

**Why P1**: The figures a bench judges.

**LGN-05** (the figures)

1. WHEN a `loop` run completes THEN the outcome SHALL hold, for each frequency where `abs(T) = 1`, that frequency and the phase margin there, and the smallest phase margin of them.
2. WHEN a `loop` run completes THEN the outcome SHALL hold, for each frequency where the phase of `T` reaches an odd multiple of 180 degrees, that frequency and the gain margin there in decibels, and the smallest gain margin of them.
3. WHEN a `loop` run completes THEN the outcome SHALL hold the smallest `abs(1 + T)` over the sweep and its frequency.
4. IF `abs(T)` is above 1 at `to` THEN the system SHALL fail the run, saying that the sweep ends before crossover and naming `to`.
5. WHEN `abs(T)` is below 1 at every frequency of the sweep THEN the outcome SHALL hold no phase margin and say so, and the `phase_margin` target SHALL not be written.
6. WHEN `K / (1 + s/p)^3` built from three buffered RC sections runs `loop` THEN the gain margin SHALL be `8 / K` and its frequency `sqrt(3)·p / (2·pi)`, and the phase margin the closed form's, under `LOOP_MARGIN`.

**LGN-07** (the checks)

1. WHEN a `loop` run completes THEN the system SHALL write, under the probe's instance path on the stream `checks`, one `target` record for each of `phase_margin` and `distance`, whose `margin` is `(value - limit) / limit`.
2. WHERE the run gives `gain_margin` the system SHALL write a `target` record `gain_margin` by the same rule.
3. WHEN a `loop` run completes THEN the system SHALL write one `require` record `margins` whose `pass` is true when every target written has a margin of 0 or more.
4. WHERE no limit key is given the limits SHALL be 45 degrees for `phase_margin` and 0.5 for `distance`.
5. WHEN `piperine test` judges a `loop` run whose phase margin is 30 degrees under the default limits THEN it SHALL fail, and the terminal SHALL show the `margins` check with the three figures.

**Independent Test**: `cargo test -p piperine-api --test analyses loop_margins`, `cargo test -p piperine-parity --test parity loop`.

---

### P2: The phase budget

**User Story**: As a designer whose margin is thin, I want to know which block spends the phase, so that I know what to change.

**Why P2**: A margin says the loop is bad, not where.

**LGN-06** (rows that close)

1. WHERE `path` is given the outcome SHALL hold, at the frequency of the smallest phase margin, one row per pair of successive nodes with the gain in decibels and the phase in degrees of `V(next) / V(previous)`, both read from the solution of the series-potential right side.
2. WHERE `path` is given the outcome SHALL hold one more row, "probe-point loading", with the gain and phase of `T` over the product of the rows of criterion 1 with its sign reversed.
3. The phases of every row of the budget SHALL sum to the phase of `T` at that frequency plus an odd multiple of 180 degrees, to within 1e-9 degrees, and the outcome SHALL hold that multiple as the row "inversion".
4. WHEN the loop gain with a node of `path` held at zero is not below the bypass fraction of `abs(T)` THEN the two rows on either side of that node SHALL be given as one row naming both blocks, and the report SHALL say that a path goes around the node.
5. WHEN the `margins` check fails and a budget exists THEN its message SHALL name the row with the largest phase lag.
6. WHEN a one-way loop of a source impedance `Zs` driving `Zr` at the probe, with unloaded gain `A`, runs `loop` THEN the row "probe-point loading" SHALL equal `A·Zr² / ((Zs + Zr)·(A·Zr + Zs))` under `AC_MAGNITUDE` and `AC_PHASE`.

**Independent Test**: `cargo test -p piperine-api --test analyses loop_budget`.

---

### P2: The verdict is confirmed

**User Story**: As a designer, I want to know the margins did not mislead me, so that an unstable open loop does not pass.

**Why P2**: Margins read from `T` are wrong when the loop is unstable with the probe's transmission removed.

**LGN-09** (poles, or a count)

1. WHEN a `loop` run completes and no `delay` or `convolve` entry is in the probe's analog region THEN the outcome SHALL hold the finite roots of the whole circuit's pencil, and the system SHALL write a `require` record `stable` whose `pass` is true when no root has a positive real part.
2. WHEN a `delay` entry is in that region, no `convolve` is, and the delayed terms are of lower degree than the rest, THEN the system SHALL count the roots with positive real part by the argument principle (Q8 (a)) and write `stable` from the count.
3. IF a `convolve` entry is in that region, or the guard of the pencil finds an entry that is not affine in `jw`, or the delayed terms are not of lower degree, THEN the system SHALL write no `stable` record and SHALL write a warning record on `sim` saying that the verdict is unconfirmed and why.
4. WHEN the three-pole loop of LGN-05 runs with `K = 8` THEN the outcome SHALL hold a pair of roots at `±j·sqrt(3)·p` under `PZ_ROOT` and a phase margin and a gain margin of 0 under `LOOP_MARGIN`.
5. WHEN `K·exp(-s·td) / (1 + s·tau)` runs with `K` on either side of its closed-form critical gain THEN the count SHALL be 0 below it and 2 above it.
6. WHEN a loop whose margins are positive has a root with a positive real part THEN `stable` SHALL fail and its message SHALL give that root.

**Independent Test**: `cargo test -p piperine-api --test analyses loop_confirmed`.

---

### P2: The margins in a batch

**LGN-08**

1. WHEN a sweep, a Monte Carlo run or an optimization runs over a `loop` request THEN each point's `Verdict` SHALL hold the targets and requires of LGN-07 and LGN-09, with no code in `piperine-api::batch` that names the analysis.
2. WHEN an optimization with `objectives = ["phase_margin"]` and the default method varies the compensation capacitor of the three-pole loop THEN it SHALL end at a candidate whose phase margin is above the start's.
3. IF that optimization gives `method = "gradient"` THEN the system SHALL refuse it with `P0010` before any candidate runs.

**Independent Test**: `cargo test -p piperine-api --test host loop_batches`.

---

### P2: The report states its limits

**LGN-10**

1. WHEN a `loop` run prints its report THEN it SHALL say that the margins are of the probed loop with every other loop closed.
2. WHEN an instance of the probe's analog region reads `now()` in `analog` THEN the report SHALL list it under "time-dependent, taken at t = 0".
3. WHEN the report gives roots THEN it SHALL say that they are of the whole circuit, not of the probed loop alone.
4. WHEN a budget is given THEN the report SHALL say that its blocks are voltage ratios in place, each loaded by the next.

### P3: Proofs and documents

**LGN-11** (oracles)

1. WHEN the twin `loop_three_pole` (`.msl` and `.cir`) runs THEN `T` SHALL agree with the closed form at every frequency under `AC_MAGNITUDE` and `AC_PHASE`.
2. WHEN that twin runs THEN `T` SHALL agree, under the same constants, with the `T` formed from two ngspice `.ac` runs of the `.cir` written by hand (a 0 V source and a current source at the probe, each given `ac 1` in turn) and the same two-port formula.
3. WHEN a twin whose probe sits between two comparable impedances runs THEN criterion 2 SHALL hold for it as well.
4. No test of this feature SHALL compare two numbers with a literal bound.

**LGN-12** (documents)

1. The system SHALL carry the amendments of Q12 in `docs/spec/` and a Book chapter whose listings are rows of `tests/book/inventory.tsv`.

---

## Edge Cases

- IF the operating point does not converge THEN the system SHALL fail as `ac` does, with the same code.
- IF a model writes `finish` at the operating point THEN the system SHALL give an empty table and no check, as §19 rule 5 has it for a sweep.
- IF the probe's two terminals are the same net THEN the system SHALL refuse the run with `P0010`.
- IF the matrix is singular at a frequency THEN the system SHALL fail naming the frequency and the unknown, as `ac` does.
- WHEN `T` is 0 at every frequency and no discrete path exists THEN the outcome SHALL say that no loop passes through the probe, and `margins` SHALL pass.

---

## Limits the report states

Printed with every report, not only written here: the loop is the probed one, the others closed (LGN-10 AC 1); what
was held constant (LGN-04 AC 2); what was taken at `t = 0` (LGN-10 AC 2); roots are the circuit's (LGN-10 AC 3);
budget rows are in-place ratios (LGN-10 AC 4); "unconfirmed" and why (LGN-09 AC 3). One limit cannot be detected and
is stated always: **a loop switched by a time-dependent source written in `analog` (a PWM made with `now()`) gets the
margin of the circuit frozen at `t = 0`**; LGN-10 AC 2 lists the candidates but cannot tell a load step from a clock.

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| LGN-01 | P1: the loop gain | Design | Pending |
| LGN-02 | P1: the loop gain | Design | Pending |
| LGN-03 | P1: the loop gain | Design | Pending |
| LGN-04 | P1: refused loops | Design | Pending |
| LGN-05 | P1: margins | Design | Pending |
| LGN-06 | P2: the phase budget | Design | Pending |
| LGN-07 | P1: margins | Design | Pending |
| LGN-08 | P2: batches | Design | Pending |
| LGN-09 | P2: confirmed | Design | Pending |
| LGN-10 | P2: limits | Design | Pending |
| LGN-11 | P3: oracles | Design | Pending |
| LGN-12 | P3: documents | Design | Pending |

**Coverage:** 12 total, 0 mapped to tasks (no tasks yet, by the user's instruction).

## Dependencies

| Depends on | For |
| ---------- | --- |
| Everything on `origin/all-join-round-5` merged to `main` (host analyses, batches, gradients, `RunOutcome`) | the API this feature adds one analysis to |
| The one table of request keys (host document Q24), if it has landed by then | the keys of LGN-02 are rows of it; otherwise they join the four lists as `sp`'s did |

## Sources

- `/var/tmp/spec-closure/loop-stability-idea.md` (user, 2026-12-25) - the idea; the coordinator's ten review points, which the user read and liked.
- `docs/spec/part_v_execution.md` §16.1 rule 4, §16.2 (a discrete carrier is constant in a sweep), §16.3; `part_vi_io.md` §19 rules 14 and 15.
- `crates/piperine-solver/src/analyses/{ac,small_signal,pz,pencil,sp,transfer_input}.rs`; `crates/piperine-api/src/{request.rs,verdict.rs,outcome.rs,batch.rs,session/small_signal.rs}`.
- `.specs/features/{periodic-small-signal,gradients,sweeps-montecarlo-optimization,host-analyses}/spec.md`; `GAPS.md` V16, H15.
- M. Tian, V. Visvanathan, J. Hantgan, K. Kundert, "Striving for small-signal stability", IEEE Circuits and Devices, 2001.

## Success Criteria

- [ ] The three-pole loop's margins match the formula, and its marginal case puts poles on the imaginary axis.
- [ ] The buck is refused by name.
- [ ] A bench fails `piperine test` on a thin margin with no line of MSL written for it beyond the probe.
- [ ] No file of `piperine-api/src/batch/` changes.
