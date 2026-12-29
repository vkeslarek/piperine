# Gradients Specification

> **Refined 2026-12-23** against the code of `host-wave-base` (`e361d89ba`), the approved host API and the plans of `sweeps-montecarlo-optimization` and `host-analyses`. Every change is in "Changes of the refinement"; what the planner settled is in "Settled in planning, for the user's review". The approval below is of the text of 2026-11-18; the refined text waits for the user. Position: the host group, item 9 of `ROADMAP.md`.

**Approved**: 2026-11-18 - user: "Sobre as open questions, vou de aceito todas ok?" (every open question takes its recommended option; exceptions noted where the user decided otherwise)

**Size:** L, 41 tasks (7 of them merge, measurement, Book, verification and close). The split this line once offered (the event rules GRD-07 to GRD-10 as a feature of their own) is not taken: a step cannot be differentiated without the motion of its ends, so the two halves share every file. Part of the host-iii group (`.specs/features/host-iii/spec.md` holds the group's "Gaps closed" table).

## Questions answered (user, 2026-11-18: every recommendation accepted - "Sobre as open questions, vou de aceito todas ok?")

| # | Question | Options | Recommendation |
| - | -------- | ------- | -------------- |
| Q1 | How does the sensitivity of a real **carrier** (§23.3 rule 4: `s_q` held with the value and read by every reader) travel? The device ABI (MD-61) carries values and first partials against unknowns and params, nothing per carrier per param | (a) an ABI extension: each real net carries a sensitivity lane per gradient param, and the generated code of a reaction computes `∂x/∂p` and `ẋ` of what it commits (`.specs/features/device-abi/abi.md` amended, MD-61 amended); (b) no ABI change: analytic sensitivities for the analog part only, and every event-path effect by whole-run finite differences (two runs per param), `E0807`/`E0808` detected by comparing the event lists of the perturbed runs; (c) (b) now, (a) later | **(a)**. §23.3's rules 2 to 4 are exact; finite differences cannot tell a grazing crossing from a steep one (`E0807`) and cost two full runs per param. (b) remains the test oracle in every case. With (b), GRD-09 is rewritten as finite differences and GRD-10's detection becomes a comparison |
| Q2 | Forward or adjoint sensitivities along a transient? | (a) forward: one sensitivity system per gradient param, solved with the step's own factored matrix, cost proportional to the number of params, works with MD-66's last-step memory; (b) adjoint: one backward pass per record field, cost proportional to the number of outputs, needs the whole trajectory kept (against MD-66); (c) forward for transients, the existing adjoint (`analyses/adjoint.rs`) for an operating point | **(c)**. Forward fits events (saltation is a forward jump) and the memory rule of `long-run`; the DC adjoint already exists and is the cheap case for many params |
| Q3 | Which quantities get a gradient, and where does a user ask? | (a) a record's real fields only (§23.3's definition), from `piperine-api` after a run; (b) (a) plus the printed analog signals per row, as columns `d(<signal>)/d(<param>)`; (c) (b) plus a run key `gradients = [param paths]` and its flag, printing both | **(c)**. Records are the spec's gradient; per-row sensitivities are its "sensitivity" (a quantity of the trajectory) and are what a plot needs; the key follows MD-65 item 2 |

**What later decisions changed.** Q1's answer (a) is replaced by **(c)** (Q18 of the approved host API, decided by the orchestrator under the user's delegation): no ABI change now, exact derivatives in the analog part, differences where a reaction runs; sensitivity lanes in the ABI wait for ABI 1.1. Q2's (c) is confirmed by the user's Q19 (2026-12-10): **a transient is differentiated forward**. Q3 (c) stands.

## Changes of the refinement

| # | What changed | Why |
| - | ------------ | --- |
| 1 | Q1 (a) becomes (c): no lanes in the ABI; a commit's sensitivity is a central difference of the reaction itself (GRD-09) | Q18 of the approved host API |
| 2 | GRD-09 AC 8: `q.known_or(d)` becomes the `Option` and `Logic` rule of §23.3 4g | `explicit-unknowns` removed the known flag |
| 3 | GRD-12 AC 4 (the interpreter) becomes the refusal of analyses with no gradient; its out-of-scope row is gone | the interpreter was removed (MD-92) |
| 4 | The oracle's step is relative 1e-3 and 5e-4, not 1e-6 | at 1e-6 the noise of a whole run, divided by the step, is larger than the bound |
| 5 | GRD-07 AC 11: the finite-difference oracle runs on `gradient_buck.msl`, a small voltage-mode loop; `examples/buck` proves GRD-11 | the buck's ADC rounds to a code, so a finite difference of whole runs steps with it |
| 6 | GRD-10 AC 1 and AC 2 give their thresholds exactly | "the oracle's step" and "the slope bound" were not testable |
| 7 | New: GRD-15 (`method = "gradient"`), GRD-16 (`last_accepted`, from SM-18 AC 6 of `spec-closure`), GRD-17 (a param read only through a derived param) | the optimizer refuses the method until this feature; `ROADMAP.md`; a defect found while planning |
| 8 | Names of the day: `docs/abi/` for `abi.md`; `RunOutcome`; the Book's tests in `tests/book/` | `device-abi-simplification`, `host-analyses`, `code-clarity` |

## Settled in planning, for the user's review

None blocks the work: each has a default the tasks follow.

| # | Decision | The alternative, and why not |
| - | -------- | ---------------------------- |
| R1 | **Transients are forward, never adjoint** (the user's Q19). The task that ordered this plan spoke of an adjoint through the TR-BDF2 steps | an adjoint needs the whole trajectory with its factors in memory, against MD-66 (design, "Why not the adjoint") |
| R2 | A param's tangent in a device is one more instance of the block the printer already writes (`RealDual<1>`), not a new variable of the tangent pass of `piperine-ir` | the pass would print two to three times the slice as new source; the instance prints none |
| R3 | `E0807`: the crossing lies within its `ttol` of an extremum of `e` | any slope threshold in volts per second is arbitrary |
| R4 | `E0808` is found inside the run (an extremum of `e` within reach of a relative change 1e-6 of `p`; a reaction whose commits change; two moving events that would swap) and not by comparing whole runs | two more runs per param |
| R5 | `gradients` on a signal of `ac`, `noise`, `sp`, `tf`, `pz`, `sens` or `pss` is refused with `P0010` | they need second derivatives of the devices |
| R6 | A run with `gradients` compiles another library and runs its domains unfused; its values are the same bytes | fused units would need tangents of their own |
| R7 | `method = "gradient"` is a sequence of linear programs in a trust region, in the box the simplex search already uses | a quasi-Newton method does not fit `combine = "worst"`, which has corners |
| R8 | An `IRREVERSIBLE` reaction (firmware) that writes a real carrier has no gradient: refused naming the instance. **PARA REVISAO**: what it writes loses its derivative during the run, by name, where a value it reads moves; the run is not refused (old wording kept) | it cannot be called again to difference it |
| R9 | `ToleranceContract::GRADIENT` is relative 1e-4, absolute 0 | derived in design, "Oracles"; no existing constant fits a finite difference |

## Problem Statement

§21 rule 7 defines gradient params and §23.3 defines the gradient of a record across events: between events the solver's sensitivities, a located event that moves with the params (saltation), scheduled times that move, and commits of real values that carry a sensitivity, with `E0807` to `E0809` where no gradient exists. None of it is reached from MSL (`GAPS.md` H8). The solver has a DC adjoint (`piperine-solver/src/analyses/adjoint.rs`) and a finite-difference `.sens` (`finite_difference_sensitivity.rs`, the run key `sens`), both at an operating point, with `∂F/∂p` from the device ABI's partials or by differencing (`sensitivity.rs`). Nothing differentiates a transient, an event time or a record.

## Goals

- [ ] Elaboration finds the gradient params and the host lists them, each with why it has none when it has none.
- [ ] After `op`, `dc` and `transient`, a host reads `∂(record)/∂p` for every real field of every record and every gradient param.
- [ ] Every gradient agrees with a central finite difference of whole runs under a new gradient constant of `ToleranceContract`.
- [ ] A grazing crossing, an event that appears or disappears, and a param with no gradient give `E0807`, `E0808` and `E0809` instead of a number.
- [ ] The optimizer of `sweeps-montecarlo-optimization` accepts `method = "gradient"`.
- [ ] Computing gradients leaves the run's values, event times and records bit-identical.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| The periodic small-signal and periodic noise response (§23.3 rule 4h) | `periodic-small-signal` (V16); it reuses rule 4 with a phasor in place of `dp` |
| Second derivatives; `objective = "yield"` with `method = "gradient"` | a yield is a count of draws and has no derivative: refused by name (GRD-15) |
| Gradients of a signal of `ac`, `noise`, `sp`, `tf`, `pz`, `sens` or `pss` | Not in §23.3, whose gradient is of a record; refused by name (R5) |
| Sensitivity lanes in the device ABI | ABI 1.1 (Q18) |
| Gradients through an `extern "osdi"` model | `foreign-models`; refused naming the instance with `E0809` until then |
| Gradients of a composite record field other than its float leaves | §23.3's resolution: each float leaf carries its own; `composite-values` gives the composites |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Carrier sensitivities | a central difference of the reaction (Q18 (c)) | no ABI change now | n - orchestrator, delegated (Q18) |
| Transient method | forward in every analysis, by the fewer solves of one for each param and one transposed for each unknown; the separate DC adjoint of Q2 (c) was reached by no run and is deleted (finding 8 of the closing review) | Q2 recommendation, then the simplification review | y - user 2026-12-10 (Q19); the deletion: the user's decision on finding 8 |
| Quantities and surface | records, per-row signals, run key (Q3 (c)) | Q3 recommendation | y - user 2026-11-18 (Q3) |
| The oracle | a closed form where one exists; else the central finite difference of whole runs at `p(1 ± 1e-3)` and `p(1 ± 5e-4)`, whose disagreement bounds its own error, compared under a new `ToleranceContract::GRADIENT` with its rationale; for an operating point also ngspice's `.sens` | MD-38; the test never reads the implementation's derivative code | n - planner |
| Excluded params | the run key `exclude_gradients = [paths]`, with its flag | the approved host API (B5) | y - approved API |
| Gradient params when none is asked | none computed: a run with no `gradients` costs what it costs today | the trajectory rule and MD-66 | n - planner |
| Grazing threshold | `t*` within `ttol` of the extremum of `e`: `abs(de/dt) <= abs(d2e/dt2) * ttol` | a crossing whose time cannot be told from its extremum has no defined `dt*/dp` | n - planner (R3) |
| Which record a diagnostic replaces | every record whose value depends, through the dependency analysis of §21, on the named event | §23.3: "`E0807` and `E0808` replace the number for the records that depend on the named event" | y - spec |

**Open questions:** none - answered 2026-11-18, and the later points settled above for the user's review.

**Implicit-requirement dimensions.** Input validation and bounds: GRD-03, GRD-10 AC 3. Failure and partial-failure states: GRD-10 (no gradient for some records, numbers for the rest). Idempotency and retry: GRD-11 (the run with and without gradients is the same). Auth and rate limits: N/A, a local tool. Concurrency and ordering: GRD-07 AC 3 (events at one instant in microstep order). Data lifecycle: GRD-12 AC 3 (sensitivities kept as rows, not steps, MD-66). Observability: GRD-02 (why a param has no gradient). External-dependency failure: the parity test fails without ngspice, as every parity test. State-transition integrity: GRD-11.

---

## User Stories

### P1: Which params have a gradient ⭐ MVP

**User Story**: As a host author, I want to know which params have a gradient and why the others do not, so that I ask only for what exists.

**Why P1**: §21 rules 7 and 10, §23.3 rule 6.

**Acceptance Criteria**:

1. The system SHALL mark as a gradient param every `f64` param that reaches a contribution, a probe-reading expression or an event time, found by dependency analysis at elaboration (GRD-01)
2. The system SHALL mark as having no gradient every param that only selects (`match`, `if`, generation) or only feeds discrete values that are not real (GRD-01)
3. WHEN a host asks a session for its metadata THEN each param SHALL carry its gradient flag and, when it has none, the reason (selects, discrete only, structural, not `f64`) (GRD-02)
4. WHEN `piperine info` runs THEN its `params` table SHALL have a column `gradient` (GRD-02)
5. WHEN a run gives `exclude_gradients` THEN the system SHALL treat those params as having no gradient for that session (GRD-03)
6. IF an `exclude_gradients` entry names no param THEN the system SHALL report `E0801` naming it (GRD-03)

**Independent Test**: `piperine info` on a module with a `where`-only param, a selecting param and a resistance lists one gradient param and two reasons.

---

### P1: Gradients at an operating point ⭐ MVP

**User Story**: As a designer, I want `∂(record)/∂p` and `∂v/∂p` at an operating point for every gradient param, so that I size a bias network.

**Why P1**: the adjoint exists; this connects it.

**Acceptance Criteria**:

1. WHEN an `op` or `dc` run gives `gradients` THEN the system SHALL give, per printed signal and per real field of every record emitted at the operating point, its derivative with respect to each named param, at each sweep point (GRD-04)
2. WHEN more than one param is named at an operating point where no reaction has written a real carrier THEN the system SHALL compute the derivatives of one output by one transpose solve, whatever the number of params (GRD-04)
3. WHEN a record's field is an expression of probes and params THEN its derivative SHALL be the chain rule through that expression, from the derivatives of the probes and the param's own partial (GRD-05)
4. WHEN the twin `sens_divider` runs `op` with `gradients` of both resistances THEN each derivative SHALL agree with ngspice's `.sens` under `ToleranceContract::SENSITIVITY` (GRD-13)
5. WHEN a param reaches a device only through a param another instance derives from it THEN its derivative SHALL be the chain rule through the derived param, for this feature and for the existing DC adjoint, never 0 (GRD-17)

**Independent Test**: a divider's output record `ratio` differentiated with respect to `r1.r` equals `-r2 / (r1 + r2)^2`.

---

### P1: Gradients along a transient ⭐ MVP

**User Story**: As a designer of a switching circuit, I want the derivative of a record emitted at the end of a transient with respect to my params, across the events of the run.

**Why P1**: H8's core: §23.3 rules 1 to 4.

**Acceptance Criteria**:

1. WHEN a `transient` run gives `gradients` THEN the system SHALL integrate the sensitivity of every analog unknown with respect to each named param along the run, with the run's own steps and integration method (GRD-06)
2. WHEN a `cross` of `e` is located at `t*` THEN the system SHALL give `dt*/dp = -(∂e/∂p) / (de/dt)`, with `∂e/∂p` including the state's own sensitivity (GRD-07)
3. WHEN the right-hand side changes across a located event THEN the system SHALL add the saltation correction (the change of the right-hand side times `dt*/dp`) to the state's sensitivity at `t*` (GRD-07)
4. WHEN several events occur at one instant THEN the system SHALL apply their corrections in microstep order (GRD-07)
5. WHEN an `at` or `after` time is computed from params THEN its `dt/dp` SHALL be the derivative of the expression that gives it (GRD-08)
6. WHEN a reaction commits a real value `x` to a carrier `q` THEN `q` SHALL hold `s_q = ∂x/∂p + ẋ · dt*/dp` until its next commit, and every reader SHALL differentiate through `q` with `s_q` (GRD-09)
7. WHEN a reaction commits a value that is not real THEN it SHALL set no sensitivity, and its effect on a record SHALL be the motion of the event times it causes (GRD-09)
8. WHEN a real expression reads a `Logic` or an `Option` carrier THEN the carrier SHALL contribute no sensitivity and the expression SHALL carry that of the other quantities it reads (GRD-09)
9. WHEN the twin `cmp_edge` (the `Comparator` of §13 driven by a ramp, threshold `vth`) runs THEN the edge time's derivative SHALL equal `1 / v'(inp)(t*)` within `ToleranceContract::GRADIENT` (GRD-13)
10. WHEN a record of a run that crosses events is differentiated THEN each gradient SHALL agree with the central finite difference of whole runs under `ToleranceContract::GRADIENT` (GRD-13)
11. WHEN `gradient_buck.msl` (a voltage-mode buck closed by a sampled real-valued regulator) runs 50 µs with `gradients` of the output capacitance THEN the gradient of a record of the output voltage at 50 µs SHALL agree with the finite-difference oracle under `ToleranceContract::GRADIENT` (GRD-13)
12. WHEN a model reads `last_accepted(x)` in a transient THEN its sensitivity SHALL be that of `x` at the previous accepted point (GRD-16)
13. WHEN a transient with `gradients` runs THEN the system SHALL keep for them memory proportional to the number of params and to the live state of the circuit, never to the number of steps (GRD-06)

**Independent Test**: an RC charged until a `cross` sets a `Bit<f64>` sample; the sample's gradient with respect to `r` matches the finite difference.

---

### P1: No gradient, named ⭐ MVP

**User Story**: As a host author, I want a diagnostic naming the event when a gradient does not exist, so that I never optimize on a wrong number.

**Why P1**: §23.3 rule 5; `E0807` to `E0809`.

**Acceptance Criteria**:

1. IF a `cross` is located within its `ttol` of an extremum of its expression THEN the system SHALL give `E0807` naming the `cross` instance and `t*` in place of the gradient of every record that depends on it (GRD-10)
2. IF an event would appear, disappear or change its order with another when a param moves by a relative 1e-6 THEN the system SHALL give `E0808` naming the event in place of the gradient of every record that depends on it (GRD-10)
3. IF a gradient is requested with respect to a param that has none, or that the session excludes THEN the system SHALL refuse with `E0809` naming the param and the reason of GRD-02 (GRD-10)
4. WHEN some records depend on a named event and others do not THEN the system SHALL give numbers for the others (GRD-10)
5. IF an `IRREVERSIBLE` reaction reads a value that moves with a param THEN the system SHALL give `P0010` naming the instance in place of the derivative by that param of every record that depends on what the reaction writes, and SHALL go on (GRD-10). **PARA REVISAO**, approved by the coordinator. Old wording: IF an `IRREVERSIBLE` reaction writes a real carrier that a gradient would cross THEN the system SHALL refuse with `P0010` naming the instance

**Independent Test**: a parabola that just passes a threshold gives `E0807` naming the crossing; a param feeding only a `match` gives `E0809`.

---

### P1: The trajectory does not move ⭐ MVP

**User Story**: As the owner of every result, I want gradients to be read-only.

**Why P1**: §23.3's dynamic semantics.

**Acceptance Criteria**:

1. The system SHALL give, with `gradients` and without, the same accepted times, values, event times and records, bit for bit (GRD-11)
2. The system SHALL compute nothing for gradients in a run that names none (GRD-11)

**Independent Test**: the 50 µs run of `examples/buck` with and without `gradients` prints the same bytes.

---

### P2: Reading gradients

**User Story**: As a host author, I want gradients from the library and from a run key.

**Why P2**: Q3 (c).

**Acceptance Criteria**:

1. WHEN a session has run with `gradients` THEN `piperine-api` SHALL give, per record, per real field and per param, the derivative or the diagnostic that replaces it (GRD-12)
2. WHEN a run with `gradients` completes on the command line THEN the system SHALL print, after the table, one gradient table with the columns `record`, `field`, `param` and `value`, a diagnostic printed in place of `value` (GRD-12)
3. WHEN a transient with `gradients` prints signals THEN the system SHALL add the columns `d(<signal>)/d(<param>)` on the run's rows, keeping rows and never steps (MD-66) (GRD-12)
4. IF `gradients` is given to an analysis whose signals have none (`ac`, `noise`, `sp`, `tf`, `pz`, `sens`, `pss`) THEN the system SHALL report `P0010` naming the analysis (GRD-12)
5. WHEN the Python host runs with `gradients` THEN `session.outcome.gradients` SHALL give the same entries, a missing value as `piperine.NoGradient` with its code (GRD-12)

**Independent Test**: `piperine run cmp_edge --gradients cmp.vth` prints the edge record's derivative.

---

### P2: The optimizer takes gradients

**User Story**: As a designer sizing a circuit, I want `method = "gradient"`, so that a search over many params takes tens of runs instead of hundreds.

**Why P2**: the method is refused by name until this feature.

**Acceptance Criteria**:

1. WHEN `optimize` gives `method = "gradient"` THEN the system SHALL search with the gradients of its objectives and constraints with respect to every `vary` param, inside the `where` boxes, ranking candidates as the simplex search does (GRD-15)
2. WHEN `batch_size_rc.msl` is sized with `method = "gradient"` THEN the best point SHALL agree with `r = 1e4`, `c = 1e-9` under `ToleranceContract::OPTIMUM` in at most 40 candidates (GRD-15)
3. IF a `vary` param has no gradient THEN the system SHALL refuse with `E0809` naming it before any candidate runs (GRD-15)
4. IF `objective = "yield"` is given with `method = "gradient"` THEN the system SHALL refuse with `P0010` naming both (GRD-15)
5. IF a candidate's gradient is `E0807` or `E0808` THEN the search SHALL halve its trust region at the last point that had one, and SHALL end with that diagnostic when the region reaches the convergence size (GRD-15)

**Independent Test**: the sizing of `batch_size_rc.msl` with both methods gives the same optimum, the gradient one in fewer candidates.

---

### P3: The documents

**User Story**: As a reader of the Book and `GAPS.md`, I want gradients shown.

**Why P3**: no behavior depends on it.

**Acceptance Criteria**:

1. WHEN this feature merges THEN the Book SHALL show one gradient run of the `Comparator` example of §23.3, a listing held to the binary (GRD-14)
2. WHEN this feature merges THEN `GAPS.md` SHALL no longer list H8 nor `method = "gradient"`, and `E0807` to `E0809` SHALL no longer be in its list of codes no source mentions (GRD-14)
3. WHEN this feature merges THEN ABI §6.1.2 SHALL state the sensitivity of a `LAST_ACCEPTED` term along a trajectory (GRD-16)

**Independent Test**: `cargo test -p piperine --test book`.

---

## Edge Cases

- WHEN a param reaches only an `after` delay THEN it SHALL be a gradient param (an event time) and its gradient SHALL be carried by GRD-08.
- WHEN a commit is a settle commit at a time point chosen by step control THEN its `dt*/dp` SHALL be 0 (§23.3 rule 4e).
- WHEN a delayed commit `q <- x after d` is made THEN its sensitivity SHALL be taken at the instant it was made and its due time SHALL move by `dt*/dp + ∂d/∂p` (rule 4d).
- WHEN a record's real field is `None` THEN it SHALL have no gradient entry, not 0 (rule 4g).
- WHEN a step reads a jump THEN the sensitivities SHALL be those of the states carried and of the step that reads it (§15.2.10).
- WHEN the step after an event is retaken or revoked THEN the sensitivities SHALL return with the state they belong to.

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| GRD-01 | P1: Which params have a gradient | 1, 2 | In Tasks |
| GRD-02 | P1: Which params have a gradient | 1, 2 | In Tasks |
| GRD-03 | P1: Which params have a gradient | 1, 2 | In Tasks |
| GRD-04 | P1: Gradients at an operating point | 1, 2 | In Tasks |
| GRD-05 | P1: Gradients at an operating point | 1, 2 | In Tasks |
| GRD-06 | P1: Gradients along a transient | 1, 2 | In Tasks |
| GRD-07 | P1: Gradients along a transient | 1, 2 | In Tasks |
| GRD-08 | P1: Gradients along a transient | 1, 2 | In Tasks |
| GRD-09 | P1: Gradients along a transient | 1, 2 | In Tasks |
| GRD-10 | P1: No gradient, named | 1, 2 | In Tasks |
| GRD-11 | P1: The trajectory does not move | 1, 2 | In Tasks |
| GRD-12 | P2: Reading gradients | 1, 2 | In Tasks |
| GRD-13 | P1: Gradients (oracles) | 1, 2 | In Tasks |
| GRD-14 | P3: The documents | 2, 4 | In Tasks |
| GRD-15 | P2: The optimizer takes gradients | 1, 2 | In Tasks |
| GRD-16 | P1: Gradients along a transient | 2 | In Tasks |
| GRD-17 | P1: Gradients at an operating point | 2 | In Tasks |

**Coverage:** 17 total, 17 mapped to tasks.

## Gaps closed

| Gap | What | Requirements |
| --- | ---- | ------------ |
| H8 | gradient params | GRD-01 to GRD-03 |
| H8 | `∂(record)/∂p` | GRD-04 to GRD-06, GRD-12 |
| H8 | saltation | GRD-07 to GRD-09 |
| H8 | `E0807` to `E0809` | GRD-10 |
| H8 | "the solver's `adjoint` and `sens` are not reached from MSL" | GRD-04 (adjoint), GRD-13 (parity with `.sens`); the key `sens` was delivered by `host-ii` |
| §10 reference list | `E0807`, `E0808`, `E0809` mentioned by no source | GRD-10, GRD-14 |

## Dependencies

| Depends on | For |
| ---------- | --- |
| `spec-closure` merged, with the linear lowering of `origin/sc-g-sites-wip` | a `ddx` is linear source, which the block's tangent instance then differentiates |
| `sweeps-montecarlo-optimization` (phases 0 to 4) | `RunSink`, `DesignStructure`, `CandidateRank`, `Optimize`, `batch_size_rc.msl`, `OPTIMUM` |
| `host-analyses` (phase 1) | `RunOutcome` |
| `host-iii` | nothing needed; it edits the same transient protocol, so the two never run at once |

## Sources

- `GAPS.md` H8 and §10's list of codes; the coverage map of 2026-11-17.
- `docs/spec/part_viii_host.md` §23.2 (gradients row), §23.3 (rules 1 to 6, rule 4 in detail, `E0807` to `E0809`, the `Comparator` example); `docs/spec/part_vi_io.md` §21 rules 7 and 10.
- `crates/piperine-solver/src/analyses/{adjoint,finite_difference_sensitivity,sensitivity}.rs`; ABI §6.1.2, §7.2, §7.4, §8.5.
- The approved host API (its B5, B9, Q18, Q19) and `reference/saltation.py` (the check of the step rule).
- `.specs/STATE.md` MD-38, MD-61, MD-66; `.specs/features/dv-gradients/spec.md` (the PHDL-era plan, not carried over).

---

## Success Criteria

- [ ] Every gradient of the oracle targets agrees with finite differences under the contract.
- [ ] The three diagnostics fire on their probes.
- [ ] No run without `gradients` changes a byte.
