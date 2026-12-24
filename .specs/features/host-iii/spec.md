# Host III Specification

> **Refreshed 2026-12-23** against the branch `plan-host-iii` (`e361d89ba`: the plans of `sweeps-montecarlo-optimization` and `host-analyses` are its base) and against the host API the user approved after this spec was written. The approved answers below stand. Every change is listed in "What this refresh changed"; what the planner decided is in "Decisions for the user's review". The refresh itself is not approved yet.

**Approved**: 2026-11-18 - user: "Sobre as open questions, vou de aceito todas ok?" (every open question takes its recommended option)

**Size:** L, 38 tasks in five phases (`tasks.md`).

## Questions answered (user, 2026-11-18)

| # | Question | Answer |
| - | -------- | ------ |
| Q1 | How does a Rust host sequence a run? | **(a) pull**: `Session::run_until` runs the transient to the first wait that fires or to a stop, suspends it there and returns; the host reads and acts, then calls again. |
| Q2 | What can a host wait on? | **(c)**: a carrier's change, an edge, a record, a time and a host-armed crossing now; the model's own events by name later, as a spec change of its own. |
| Q3 | When may a host force a node? | **(b)**: only a node named by `Session::forceable` before the run. A discrete carrier can be forced at any time. |
| Q4 | The open points of §16.4 | **G.33 (a)**: `is_static()` is false in an analysis run at a transient's last instant. **G.34 (a)**: nothing made during it survives; the transient's state is restored. **G.35 (a)**: no continuation after a `finish` record. |

Added by the approved host API: `Wait::Equals` (the carrier changes and takes the given value); "pull controls, push observes" (`RunSink` sees rows, records and progress, read only); a cancel is a stop the run can go on from; one `set` and one `drive` taking a `HostValue` and an `At`.

## Decisions for the user's review

Each is written into the plan on the choice shown. The last column names the tasks another answer changes.

| # | In plain words | Options | Chosen, and why | Tasks |
| - | -------------- | ------- | --------------- | ----- |
| R1 | **Does stopping to look change the analog waveform in the last digits?** The approved text says a run that is suspended and resumed gives "the same rows". A stop must be a point the solver really solved, so an analog run that stops takes its steps at slightly different times. | (a) discrete values and records are identical, analog values agree within the ngspice tolerance (`TRAN_VOLTAGE`); (b) bit for bit: when the host does nothing at the stop, the solver throws the stop away and takes the step it would have taken, at a cost of about three more delicate tasks and a second solve per stop | **(a) - approved by the user, 2026-12-23 ("Pode seguir")**. It narrows an approved sentence (HIII-05) and the "byte a byte" of the approved API, so it needed the user's yes. It is what §17.2 already says of a scheduled time, and nothing accepted is ever solved twice | T9, T12, check C19 |
| R2 | **A run you interact with is not fused.** The digital speed-up runs several microsteps of a block in one call, and a host cannot stop inside one. | (a) `run()` stays fused; a run started with a wait, a stop or a carrier force runs block by block, and a wait on a carrier in a run already started fused is refused, naming the option; (b) always refuse and ask for `fusion = Members`; (c) unfuse only the blocks the host touches | **(a)**: one rule, nothing to configure in the common case, results equal either way. (c) needs the waits to be known before the run and belongs to `fusion-widening` | T20, T21 |
| R3 | **The buck start-up (S1) test does not run in every `cargo test`.** It simulates 1.2 ms of the closed loop, minutes of machine time; the approved text put it in the default run. | (a) S1 joins the other nine scenarios in the buck stage of the gate, and a small design with the same mode/power-good sequence runs by default; (b) S1 by default | **(a)**: the user's gate policy keeps the buck runs in their own stage | T28, T29 |
| R4 | **Step size after continuing.** The default largest step is the stop over 100. | (a) after `continue_to(t2)` the default becomes `t2 / 100`; (b) it stays what it was | **(a)**: §16.4 says it is the same transient with a later stop. A `max_step` the user wrote never changes | T13 |
| R5 | **At time 0 a wait is reported after the operating point has settled**, not between its rounds. | (a) as said; (b) inside the rounds | **(a)**: between rounds the node voltages are iterates, not values | T10 |
| R6 | **Which other approved API changes land here.** This feature already breaks `set_at`, `set_text`, `drive_pattern` and `source_at`. | (a) also move `Session::circuit` and `Session::ir` to `piperine::advanced` and give failures one `Code` type, so hosts are broken once; the single `RequestKey` table stays out, since this feature adds no key; (b) leave all three out | **(a)** | T23 |
| R7 | **What a force leaves in the records.** `spec-closure` settles the stream (`sim`) and two fields: `kind` and `target`. The approved criterion here also asks for the value. | (a) a third field, `value`, on a `force` record; (b) `kind` and `target` alone | **(a)**: without the value the record does not say what was done to the design | T22, T32, check C5 |

## What this refresh changed

| Was | Is | Why |
| --- | -- | --- |
| `host-ii`, `solver-hygiene`, `msl-fixes` "in flight" | delivered; exact re-entry (`ReentryState` with the step controller and Newton history) exists and is not used by a live session | code of the branch |
| a live solver "or re-entry when the session was closed" | the live solver only; a closed session is gone | one mechanism |
| noise at a last instant "once it exists", blocked by L45 | unconditional (AC 53): `analysis = "noise"` was delivered by `analog-operators` | `GAPS.md` H2 |
| H14, H16, H17, operating-point variables, S-parameters, Fourier | owned by `host-analyses`; sweeps and Monte Carlo by its sibling | both plans |
| H19 (the overlay of `force`) not listed | closed here | `GAPS.md` H19 |
| `analysis(Static)` | `is_static()` | Part V of the day |
| waits: five kinds | six: `Wait::Equals` added (AC 21) | approved API |
| calls `drive`, `set_at`, `set_text`, `drive_pattern`, `source_at` | `set` and `drive` with `HostValue` and `At`; the old four are removed (HIII-16) | approved API |
| no session states | `Ready`, `Suspended`, `Finished`, `Failed`, each with the calls it takes (HIII-16) | approved API |
| no cancel, no row or progress observation | HIII-17 | approved API; the sibling left them to this feature |
| Python "is `python-host`" | HIII-18, in the same branch | PYH-16, PYH-10.2 to 10.4, PYH-13.2 |
| `Session` on one thread | `Session: Send` (HIII-19) | approved API; the sibling left it to this feature |
| nothing said of fusion | HIII-20 | fusion was delivered since |
| HIII-05 "the same rows and records" | discrete values and records exact, analog under `TRAN_VOLTAGE` | R1 |
| "removes the source's branch from the equations" at a release | the branch stays in the matrix and carries no current | a fixed bind (MD-18); the solution is the same |
| node release and "same matrix" (AC 14) | unchanged for a design that names no forceable node | - |
| buck S1 in a new target `buck_s1` | `tests/buck_scenarios.rs` | R3; no new test target |
| Book test `piperine-cli --test docs` | `cargo test -p piperine --test book` | the Book's tests moved |
| `engine.rs:199`, `digital.rs:339`, `protocol/host.rs` | the files named in `design.md` | code moved |
| "V1 position: 10" | item 9 of `ROADMAP.md` | roadmap |
| refusals "`P00xx`, in design" | `P0012` (the session's state does not take the call), `P0013` (a node not named forceable), `P0014` (a carrier wait or force in a fused run) | assigned; free in the code and in both plans |
| a force and a release recorded on `log` | on `sim`, with `kind`, `target` and `value`; this is `spec-closure` STRM-01 AC 5, check C270, and the rest of its T383, moved here | `spec-closure`, D-12: the simulator's own records go to `sim`; `log` is an ordinary stream |
| a cancel, no mechanism | the flag of the siblings (`CancelToken`, `AnalogError::Cancelled` in every analysis) pauses a session's transient instead of failing it; `CancelToken::reset` is added, since a cancelled token stays so | `origin/hw-solver`, `origin/hw-core` |
| rows of a continuation | also hold the flow of a term, which a run re-entered from a captured step did not have at its first step (AC 47) | `origin/hw-solver`, `origin/hw-terms` |
| criteria numbered per story | numbered once through the spec, 1 to 75 | so a check names one criterion |

## Problem Statement

A Rust host schedules drives and param sets before a run and then waits for the end. Part VIII §23.1 also gives it `force` and `release`, waits on the running design, reads at an instant and, through §16.4, a transient continued to a later stop or followed by an analysis at its last instant. None exists: the digital engine has no override of a net's writers, the protocol's host waiters serve event nets only and run a callback inside the instant, and `Session::run` gives its circuit away and returns when the transient is over.

## Gaps closed

| Gap (`GAPS.md`) | What of it | Closed by |
| --------------- | ---------- | --------- |
| H1 | `force`, `release` of a carrier and of a node | HIII-01 to HIII-04 |
| H1 | a wait, `fork`/`join`, a read at an instant, acting while suspended | HIII-05 to HIII-09 |
| H1 | the buck's S1 | HIII-14 |
| H6 | continued transients; an analysis at a last instant | HIII-10 to HIII-13 |
| H19 | the owner's overlay on a net | HIII-01, HIII-02 |
| `spec-closure` C270, T383 | the simulator's `force` and `release` records on `sim` | HIII-03 |
| B4 (rest), PYH-10.2 to 10.4, PYH-13.2 | the Python counterpart and the interrupt | HIII-17, HIII-18 |

## Goals

- [ ] A host forces and releases a discrete carrier and a node during a transient, each action on `sim`.
- [ ] A host runs a transient until a carrier changes, an edge, a value, a record, a time or a crossing, reads anything there, acts, and goes on.
- [ ] A transient continued to a later stop gives what one run to that stop gives.
- [ ] `op`, `dc`, `ac` and `noise` run at a transient's last instant and leave the transient as it was.
- [ ] A Python host does all of it with the same calls.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Waiting on the model's own events by name | Q2 (c): §21 gives them no path; a spec change of its own |
| An `async` host over `run_until` | a later layer over the pull calls; nothing here prevents it |
| `force`, a wait or a sequence from the command line or the manifest | decision X8: a bench in MSL is the command line's stimulus |
| `tf`, `pz`, `sens`, `sp`, `pss` at a last instant | §16.4 rule 2 names `Dc`, `Ac` and `Noise` |
| Unfusing only what a host touches | `fusion-widening` (GAPS V21, V22) |
| One `RequestKey` table for the run keys | this feature adds no key (R6) |
| Saving a suspended run to disk | not asked |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Sequencing, waits, node force, §16.4 points | Q1 (a), Q2 (c), Q3 (b), Q4 (a, a, a) | the user's answers | y - user, 2026-11-18 |
| A host action made while suspended at `(t, n)` | due at `(t, n + 1)` | §23.1, first resolution | y - spec |
| What a wait on a change sees | what the model's `changed()` sees, the initial value at time 0 included | §5.3: an initial value is a change; one rule for model and host | n - planner |
| An edge at time 0 | none: the first value has no value before it | "from false to true" needs both | n - planner |
| A stop given to `run_until` before the run's own stop | the run is suspended after the whole instant there; at the run's own stop it is finished | a read at a stop shows the settled instant | n - planner |
| A stop given to `run_until` after the run's own stop | `E0806` naming `continue_to` | the approved API: only `continue_to` moves the stop | n - planner |
| What can be forced | a whole carrier, or one element of a carrier array, whose value a `HostValue` can say; and a named node | one reader with `drive` | n - planner |
| A forced node | an ideal potential source to `gnd` | §23.1, second resolution | y - spec |
| R1 | (a): discrete values and records exact after a stop, analog within the ngspice tolerance | given there | y - user, 2026-12-23 |
| R2 to R7 | the choice in "Decisions for the user's review" | given there | n - the recommendation is followed, for the user's review |

**Open questions:** none - R1 is approved; R2 to R7 are settled by the planner and wait for the user's review.

**Implicit-requirement dimensions.** Input validation: HIII-04, AC 26, HIII-16. Failure states: AC 29, AC 30, AC 54. Idempotency: AC 4. Auth and rate limits: N/A, a local library. Concurrency and ordering: AC 27, HIII-19. Data lifecycle: AC 47. Observability: HIII-03, HIII-17. External dependencies: N/A, no service is called. State transitions: HIII-16, HIII-10, HIII-13.

---

## User Stories

### P1: Force and release a discrete carrier ⭐ MVP

**User Story**: As a verification engineer, I want to force a carrier to a value and later release it, so that I can inject a fault or hold a control line without editing the model.

**Why P1**: §23.1 rule 3.

**Acceptance Criteria**:

1. WHEN a host forces a discrete carrier to a value at time `t` THEN the system SHALL give the carrier the forced value from microstep 0 of `t`, whatever its drives write, until it is released (HIII-01)
2. WHEN a carrier's value changes at a force or at a release THEN the system SHALL fire `changed()` of that carrier at that instant (HIII-01)
3. WHEN a host releases a forced carrier THEN the system SHALL give it the value its drives resolve to at that instant, the drives having gone on updating while it was forced (HIII-01)
4. WHEN a host forces a carrier that is already forced THEN the system SHALL replace the forced value with the new one, and one release SHALL end the force (HIII-01)
5. WHEN a force or a release takes effect THEN the system SHALL deliver one record on the `sim` stream, whether or not the run names `sim`, with the action as `kind`, the path as `target`, the value of a force as `value`, and the time (HIII-03; `spec-closure` STRM-01 AC 5, C270)
6. IF a host releases a carrier or a node that is not forced and has no force scheduled before that time THEN the system SHALL refuse with `P0010` naming it, and change nothing (HIII-04)
7. IF a host forces a path that names no carrier and no node THEN the system SHALL refuse with `E0801` naming the path (HIII-04)
8. IF a host forces a carrier with a value that is not of the carrier's type THEN the system SHALL refuse with `E0802` naming the carrier and the value (HIII-04)
9. IF a host schedules a force or a release before the current time of the run, or after its stop THEN the system SHALL refuse with `E0806` naming the action (HIII-04)

**Independent Test**: a counter clocked every 100 ns whose enable is forced low from 1 µs to 2 µs holds its count over that interval and counts again after the release, and `sim` has two records.

---

### P1: Force and release a node ⭐ MVP

**User Story**: As a designer, I want to pin a node to a voltage for a while, so that I can break a loop or hold a reference during a test.

**Why P1**: §23.1's second resolution.

**Acceptance Criteria**:

10. WHEN a host forces a node named by `forceable` to a voltage at time `t` THEN the system SHALL hold the node at that voltage from the first step after `t` until the release, through a potential source to `gnd` (HIII-02)
11. WHEN a node force is applied or released THEN the system SHALL make that time a time point and a jump (§15.2) (HIII-02)
12. WHILE a node named forceable is not forced the system SHALL let the source carry no current (HIII-02)
13. IF a node force closes a loop of potential contributions THEN the system SHALL fail the run with `E0503` naming the node (HIII-02)
14. The system SHALL give a design in which no node is named forceable the same matrix and the same rows as before this feature (HIII-02)
15. IF a host forces a node that was not named before the run THEN the system SHALL refuse with `P0013` naming the node and `forceable` (HIII-04)
16. IF a host names `gnd`, or a path that is no node, forceable THEN the system SHALL refuse with `P0010` for `gnd` and `E0801` for the path (HIII-04)

**Independent Test**: an RC (1 kΩ, 1 µF, 1 V) whose capacitor node is forced to 0 V from 1 ms to 2 ms reads 0 V over that interval, and `1 - exp(-(t - 2 ms) / 1 ms)` after it.

---

### P1: Wait on the running design ⭐ MVP

**User Story**: As a verification engineer, I want to run a transient until something happens, look, act and continue, so that I can write the interactive sequences of §23.1 in a host test.

**Why P1**: §23.1 rule 2.

**Acceptance Criteria**:

17. WHEN a host calls `run_until` with waits THEN the system SHALL run the transient until the first instant at which one of the waits fires, suspend it there and return the index of the wait and the instant `(t, n)` (HIII-05)
18. WHEN a host calls `run_until` on a suspended session THEN the system SHALL continue the same transient from the suspended instant, with no accepted step taken again (HIII-05)
19. WHEN a run is suspended and resumed any number of times with no host action THEN the system SHALL give the discrete values and the records of the same run with no wait exactly, and its analog values under `ToleranceContract::TRAN_VOLTAGE` (HIII-05)
20. WHEN a host waits on a carrier's change, a rising edge or a falling edge THEN the system SHALL fire the wait at the instant `(t, n)` at which the value changes, goes from false to true, or goes from true to false (HIII-06)
21. WHEN a host waits on a carrier taking a value THEN the system SHALL fire the wait at the instant the carrier changes to that value (HIII-06)
22. WHEN a host waits on a stream THEN the system SHALL fire the wait at the instant a record of that stream is written, and give the record (HIII-06)
23. WHEN a host waits on a time `t` THEN the system SHALL fire the wait at microstep 0 of `t` and make `t` a time point (HIII-06)
24. WHEN a host waits on a crossing of `v(<path>)` through a level in a direction THEN the system SHALL locate the crossing within the run's `ttol` as `cross` does, make it a time point, and fire the wait there (HIII-06)
25. IF a wait names a path or a stream that is not in the metadata THEN the system SHALL refuse with `E0801` naming it (HIII-06)
26. IF a wait does not fit what it names (an edge of a carrier that is no `Bit<bool>`, a value that is not of the carrier's type) THEN the system SHALL refuse with `E0802` naming the wait (HIII-06)
27. WHEN several waits fire at the same instant `(t, n)` THEN the system SHALL report the first in the order the host gave them (HIII-07)
28. WHEN no wait fires before the stop given to `run_until` THEN the system SHALL suspend the transient after that instant and report that the stop was reached (HIII-07)
29. IF the transient fails while a host waits THEN the system SHALL return the solver's failure (HIII-07)
30. IF a host calls any method that runs or acts on a failed session THEN the system SHALL refuse, naming the failure the session ended with (HIII-07)
31. WHEN the model finishes the run before a wait fires THEN the system SHALL return the `finish` record as the reason of the stop (HIII-07)

**Independent Test**: the RC of the node story, waited on `v(out)` rising through 0.5 V, stops at `ln 2` ms within `ttol` plus one tick.

---

### P1: Read and act at an instant ⭐ MVP

**User Story**: As a host author, I want to read any carrier and probe any node while the run is suspended, and drive, set or force there, so that the host reacts to what it saw.

**Why P1**: §23.1 rules 2 and 4 and the first resolution.

**Acceptance Criteria**:

32. WHEN a host reads a carrier, a param or a node of a suspended session THEN the system SHALL give its value at the suspended instant `(t, n)`, whether or not the run prints it (HIII-08)
33. The system SHALL leave the rows, records and later values of a run unchanged by any number of reads (HIII-08)
34. WHEN a host drives a port, sets a param, or forces or releases a carrier at `At::Now` while suspended at `(t, n)` THEN the system SHALL apply it at `(t, n + 1)` (HIII-09)
35. WHEN a host schedules such an action at a later time while suspended THEN the system SHALL apply it at microstep 0 of that time, as one scheduled before the run (HIII-09)
36. IF a host sets a structural param while suspended THEN the system SHALL refuse with `E0803` naming the param (HIII-09)
37. WHEN a host reads a session that has not run THEN the system SHALL give a param or a carrier its value before the run, and refuse a node, or a carrier with no value yet, with `P0012` naming the missing operating point (HIII-08)

**Independent Test**: suspended at the rising edge of `valid` of a serial receiver, the host reads `byte` and finds the value the bench sent.

---

### P1: Continued transients ⭐ MVP

**User Story**: As a designer, I want to run a transient to one stop, look at it, and continue it to a later stop, so that a long run can be inspected in pieces.

**Why P1**: H6; §16.4 rule 1.

**Acceptance Criteria**:

38. WHEN a host continues a finished transient to a later stop and runs it THEN the system SHALL go on from the last instant with its time, event queue, discrete state, instance state and analog history (HIII-10)
39. WHEN a transient is continued THEN the system SHALL commit no initial value again and fire neither `changed()` nor `init()` for the continuation itself (HIII-10)
40. WHEN a transient is continued THEN `is_static()` SHALL be false in it (HIII-10)
41. WHEN a settle commit was made at the old stop THEN the system SHALL apply it at microstep 0 of the first time point after that stop (§15 S6) (HIII-10)
42. WHEN a host sets a param or drives a port at `At::Now` between the two runs THEN the system SHALL apply it as a commit at the old stop's instant, not as an initial value (§23.1 rule 11) (HIII-10)
43. IF a host continues to a stop that is not after the last instant THEN the system SHALL refuse with `E0806` naming the stop (HIII-10)
44. IF a host continues a transient that failed, or that a `finish` record ended THEN the system SHALL refuse with `P0012` naming the failure or the record (HIII-10)
45. WHEN a transient is continued from `t1` to `t2` THEN every discrete value and record after `t1` SHALL equal exactly, and every analog value under `ToleranceContract::TRAN_VOLTAGE`, those of one run to `t2` with `t1` made a time point (HIII-11)
46. WHERE no `max_step` was given the system SHALL take the new stop over 100 as the largest step of the continuation (HIII-11)
47. WHEN a run with `print_step` is continued THEN the system SHALL append the rows of the continuation to the same table, on the same grid, with no row repeated and no cell absent that the run in one go has, the flow of a term at the first step included (HIII-11)

**Independent Test**: `ClockGen` run to 1 µs then continued to 3 µs prints the edges of one run to 3 µs.

---

### P2: An analysis at a transient's last instant

**User Story**: As a designer, I want an operating point, a DC sweep, an AC sweep or a noise run taken from the state a transient reached, so that I linearize around where the circuit actually is.

**Why P2**: H6; §16.4 rule 2.

**Acceptance Criteria**:

48. WHEN a host runs `op` at a transient's last instant THEN the system SHALL solve one more instant at that time, `now()` staying, with Newton started from the transient's final solution and nothing in the queue coming due (HIII-12)
49. WHEN a host runs `dc` at a transient's last instant THEN the system SHALL sweep from that instant's discrete state (HIII-12)
50. WHEN a host runs `ac` at a transient's last instant THEN the system SHALL linearize around that instant's solution (HIII-12)
51. WHEN an analysis runs at a transient's last instant THEN `is_static()` SHALL be false in it (HIII-12)
52. WHEN `tran_rc` has run to 5 time constants and `ac` runs at its last instant THEN the table SHALL agree with ngspice's `.ac` of the same circuit under `ToleranceContract::AC_MAGNITUDE` and `AC_PHASE` (HIII-12)
53. WHEN a host runs `noise` at a transient's last instant THEN the system SHALL run it by the same rule (HIII-12)
54. WHEN an analysis at a transient's last instant ends, or fails THEN the system SHALL restore the transient's state, so that a continuation gives the bytes of a continuation without it (HIII-13)
55. IF a host asks any other analysis at a last instant, or a last instant of a run that is not a finished transient THEN the system SHALL refuse with `P0010` naming the analysis or `P0012` naming the state (HIII-12)

**Independent Test**: a diode fed through a resistor by a ramp, `ac` at the last instant, equals `ac` around the operating point at the ramp's final value.

---

### P1: One set of calls, with states ⭐ MVP

**User Story**: As a host author, I want one `set` and one `drive` that take a value and a time, and a session that says what it accepts now, so that I do not learn five methods for two actions.

**Why P1**: the approved host API; every other story is written on these calls.

**Acceptance Criteria**:

56. The system SHALL set a param through `set(path, HostValue, At)` and drive a port or a sourced node port through `drive(port, HostValue, At)`, with the checks, codes and order `set_at`, `set_text`, `drive_pattern` and `source_at` have, and SHALL no longer have those four (HIII-16)
57. The system SHALL report one of `Ready`, `Suspended`, `Finished` and `Failed` as the state of a session, with the instant of the second and third (HIII-16)
58. IF a host calls a method the session's state does not take THEN the system SHALL refuse with `P0012` naming the call and the state, and change nothing; a late subscription stays `E0805` (HIII-16)
59. WHEN a host calls `run` THEN the system SHALL give the table `run_until` with no wait and no stop gives, for every analysis (HIII-16)
60. IF a host calls `run_until` with a wait or a stop on an analysis that is no transient THEN the system SHALL refuse with `P0010` naming the analysis (HIII-16)
61. The system SHALL give each failure that has a code that code as a `Code` through `Failure::code()`, and SHALL give the bound circuit and the IR of a session only through `piperine::advanced` (HIII-21)

**Independent Test**: each call in each state, against the table of `design.md`.

---

### P1: Watch a run and stop it ⭐ MVP

**User Story**: As a host author, I want to see rows and progress while a run goes and to stop it from another thread, so that a long run is not a black box.

**Why P1**: PYH-13.2; the sibling left both to this feature.

**Acceptance Criteria**:

62. WHEN a row of a transient's table is settled THEN the system SHALL hand it to the sink, so that the rows the sink received are the rows of the table, in order (HIII-17)
63. WHEN a step of a transient is accepted THEN the system SHALL hand the sink the instant, the stop and the count of steps (HIII-17)
64. WHEN the run's `CancelToken` is cancelled THEN the system SHALL suspend the transient after the step being taken and return the reason `Cancelled`; a later `run_until` SHALL go on once the token is reset. IF the cancel is seen inside the operating point the transient begins with THEN the system SHALL end that solve, return `Cancelled` and leave the session `Ready` with everything the host said kept, so that the next call begins again (HIII-17)
65. The system SHALL let a `Session` be moved to another thread, suspended or not (HIII-19)

**Independent Test**: a run cancelled from a second thread, resumed, gives the discrete values of one never cancelled.

---

### P1: An interactive run is not fused ⭐ MVP

**User Story**: As a host author, I want waits and forces to work on any design, so that a speed-up I did not ask for does not refuse them.

**Why P1**: without it a wait on a counter's output is refused in the default configuration.

**Acceptance Criteria**:

66. WHEN a run starts with a wait or a stop given to `run_until`, or with a carrier force already given THEN the system SHALL run every instance as its own device and say so in the fusion report (HIII-20)
67. IF a host waits on a carrier or a stream, or forces a carrier, in a run that started fused and holds a fused unit THEN the system SHALL refuse with `P0014` naming the `fusion` option (HIII-20)

**Independent Test**: the same counter run by `run` and by `run_until` gives the same table and two different fusion reports.

---

### P1: The same calls from Python ⭐ MVP

**User Story**: As a Python user, I want `run_until`, `read`, `force` and the rest, so that a test bench in Python does what one in Rust does.

**Why P1**: PYH-16.4: the same branch.

**Acceptance Criteria**:

68. The Python host SHALL have every call, wait, reason and state of HIII-01 to HIII-17 with the same values, codes and order, held by `host_surface.tsv` and `api_cases.tsv` (HIII-18)
69. WHEN a user interrupts a running call with Ctrl-C THEN the Python host SHALL suspend the run, raise `KeyboardInterrupt`, and leave a session that can go on (HIII-18)
70. IF a Python sink calls the session it is observing THEN the Python host SHALL raise `HostError` naming the rule (HIII-18)

**Independent Test**: the RC crossing of the wait story from Python stops at the time the Rust host gives, bit for bit.

---

### P2: The buck's first scenario through the host

**User Story**: As the owner of the buck prototype, I want S1 written as a Rust host test, so that these calls are proven on the flagship design.

**Why P2**: the other scenarios already run.

**Acceptance Criteria**:

71. WHEN a Rust host test drives `en` high, waits on `mode` taking `Regulate` and on a rising edge of `pgood` THEN the system SHALL give times and a waveform within every limit of `examples/buck/SPEC.md` §10 S1 (HIII-14)
72. The system SHALL run the same sequence on a small design in the default `cargo test` (HIII-14)

**Independent Test**: `cargo test -p piperine --test buck_scenarios startup`.

---

### P3: The documents say what is true

**User Story**: As a reader of the spec, the Book, `GAPS.md` and `ROADMAP.md`, I want them to describe these host calls.

**Why P3**: no behavior depends on it.

**Acceptance Criteria**:

73. WHEN this feature merges THEN Part V §16.4 and Appendix G SHALL state the answers to G.33, G.34 and G.35, and Part VIII §23.1 SHALL state what a host waits on and hold no `await` sketch (HIII-15)
74. WHEN this feature merges THEN `GAPS.md` SHALL list neither H6 nor H19, nor a force, a wait or a read under H1 (HIII-15)
75. WHEN this feature merges THEN the Book SHALL show one sequence that waits, reads and forces, in Rust and in Python, each held to its output (HIII-15)

**Independent Test**: `cargo test -p piperine --test book`.

---

## Edge Cases

- WHEN a wait fires at time 0 THEN the system SHALL suspend at `(0, n)` after the operating point has settled (AC 17).
- IF a host calls `run_until` with no wait and no stop THEN the system SHALL run to the run's own stop (AC 59); the approved API makes this `run`, where the first text of this spec refused it.
- WHEN a forced carrier is a top `in` port that the host also drives THEN the system SHALL show the forced value until the release and the driven value after it (AC 3).
- WHEN the stop given to `run_until` equals a wait's time THEN the system SHALL report the wait (AC 28).
- WHEN a host forces a carrier inside a combinational cycle THEN the system SHALL settle the rest of the cycle on the forced value (AC 1).
- WHEN a step is rejected after a force became due in it THEN the system SHALL deliver the force's record once (AC 5).

---

## Requirement Traceability

| Requirement ID | Criteria | Tasks | Status |
| -------------- | -------- | ----- | ------ |
| HIII-01 | 1 to 4 | T5, T6 | Pending |
| HIII-02 | 10 to 14 | T14, T15 | Pending |
| HIII-03 | 5 | T6, T22, T32 | Pending |
| HIII-04 | 6 to 9, 15, 16 | T19 | Pending |
| HIII-05 | 17 to 19 | T9, T12, T21 | Pending |
| HIII-06 | 20 to 26 | T7, T8, T11, T20 | Pending |
| HIII-07 | 27 to 31 | T10, T21 | Pending |
| HIII-08 | 32, 33, 37 | T25 | Pending |
| HIII-09 | 34 to 36 | T18 | Pending |
| HIII-10 | 38 to 44 | T10, T13, T21 | Pending |
| HIII-11 | 45 to 47 | T13, T22, T26 | Pending |
| HIII-12 | 48 to 53, 55 | T16, T17, T24, T26 | Pending |
| HIII-13 | 54 | T16, T24 | Pending |
| HIII-14 | 71, 72 | T28, T29 | Pending |
| HIII-15 | 73 to 75 | T32, T33, T35 | Pending |
| HIII-16 | 56 to 60 | T2, T18, T21, T27 | Pending |
| HIII-17 | 62 to 64 | T10, T12, T22 | Pending |
| HIII-18 | 68 to 70 | T30, T31 | Pending |
| HIII-19 | 65 | T3, T21 | Pending |
| HIII-20 | 66, 67 | T21 | Pending |
| HIII-21 | 61 | T23 | Pending |

**Coverage:** 21 total, 21 mapped to tasks.

---

## Dependencies

| Depends on | For |
| ---------- | --- |
| `sweeps-montecarlo-optimization` phases 0 and 1 | `Project`, `Verdict`, `RunSink`, `CancelToken`, `HostValue`, `CompiledDesign`, `Solver<'s>` |
| `spec-closure` | streams are global, `sim` is reserved, a run-time warning is a `sim` record (T366): the force record is the second of its kind |
| `host-analyses` phase 1 | `RunOutcome`, `RequestAnalysis::Sp`, `Probe::OperatingPointVariable` |
| the lanes of both, merged | `session.rs`, `session/transient.rs`, `recorder.rs` and the Python session are edited by both plans; this feature starts after them |

## Sources

- The user, 2026-11-17 and 2026-11-18 (approval above), and the host API approved after it (session states, waits, sink, `HostValue`, `At`).
- `docs/spec/` Part V §15, §16.1, §16.4, §17.2, §17.3; Part VI §19; Part VIII §23.1; Appendix G G.33 to G.35; `docs/abi/` Annex D.
- `spec-closure`: STRM-01, D-12, C270, T383 (`origin/sc-join`); `origin/hw-solver` and `origin/hw-terms`, the first tasks of the siblings.
- `GAPS.md` H1, H6, H19, V21 to V23; `.specs/features/python-host/spec.md` PYH-10, PYH-13, PYH-16.
- The code cited in `design.md`.

---

## Success Criteria

- [ ] The buck's S1 runs as a Rust host test inside SPEC §10's limits.
- [ ] A continued transient equals the run in one go under the contract.
- [ ] No existing row moves: the twins print the bytes they printed.
