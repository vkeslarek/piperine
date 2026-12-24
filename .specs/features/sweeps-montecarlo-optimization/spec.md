# Sweeps, Monte Carlo and Optimization Specification

**Approved**: 2026-11-18 - user: "Sobre as open questions, vou de aceito todas ok?" (every open question takes its recommended option; exceptions noted where the user decided otherwise)

**Refined**: 2026-12-22, against `feature/spec-closure` at `63dd30971` and the host document "Piperine Host: AS-IS e TO-BE" (v2, 2026-12-10, artifact `dca6fdff-9681-44a5-aaa2-1f6d8205bf1b`), whose part B4 is the decided shape of this feature. Where the text of 2026-11-18 and that document differ, the document wins; each difference is a row of "Differences from the 2026-11-18 text". The approved decisions (Q1 to Q4) stand. The four new questions are in "Questions for the user"; the plan is written on their recommendations.

**Size:** L (`tasks.md` has the count). It starts after `spice-models` merges and runs beside `host-analyses`; its phase 0 is the host core both features build on.

## Questions answered (user, 2026-11-18: every recommendation accepted - "Sobre as open questions, vou de aceito todas ok?")

| # | Question | Options | Recommendation |
| - | -------- | ------- | -------------- |
| Q1 | Where do multi-axis sweeps, Monte Carlo and optimization live? MD-65 item 3 puts them "in the host", which is both the library and the command line | (a) `piperine-api` only (Rust host code; Python later); (b) `piperine-api`, plus run keys of `[run.<name>]` with their flags (`sweeps`, `mc`, `vary`, `optimize`), so `piperine run` and `piperine test` run them; (c) (a) plus new commands `piperine mc` and `piperine optimize` | **(b)**. MD-65 item 2 already says every run option is a key with its flag; a regression over 200 draws is a run a project keeps. The library function is the rule, the key its shell |
| Q2 | A **structural** param (§8.1.2) in a sweep, a Monte Carlo draw or an optimization: MD-18 says a sweep never re-elaborates; §23.1 rule 7 and §23.2 rule 6 say varying a structural param re-elaborates | (a) refused: only non-structural params vary, each point a `set` on the compiled design; (b) allowed: each distinct structural value is elaborated and compiled once, cached by its hash (the transpile cache already keys by hash), and the non-structural params of the point are then `set`; MD-18 is amended to say "non-structural" | **(b)**. The spec allows it and a ladder with `N` sections swept over `N` is a real use; MD-18's intent (never re-elaborate per point for a value change) stays, since one structure compiles once |
| Q3 | How are several objectives combined? §23.2 says each `target` the host picks as an objective is maximized | (a) the weighted sum, weights given per objective (default 1); (b) maximize the smallest objective margin (worst case), so every objective improves together; (c) lexicographic, in the order given | **(b)**. A margin is already normalized by its author (positive is good), so the minimum is meaningful without weights and has no tuning; (a) is offered as an option `combine = "sum"` |
| Q4 | Which optimizer runs first? | (a) derivative-free (bounded Nelder-Mead with constraint handling by penalty), which works on every analysis now; (b) gradient-based only, so it waits for `gradients`; (c) (a) now, and (b) selected by `method = "gradient"` once `gradients` lands | **(c)**. Optimization is usable before gradients exist, and the gradient method is a later option, not a rewrite |

The host document decided the rest by the user's delegation (its questions Q6, Q7, Q10, Q12, Q14 to Q17, Q21): a sink borrowed per call, `CompiledDesign` apart from `Session`, a `CancelToken`, `CompiledDesign: Send + Sync` with batches run by `jobs`, the loops as library types whose keys are the shell, a failed point as a value, the worst margin, and no `Api` prefix. They are not asked again.

## Questions for the user

Neither the approved spec nor the host document settles these. Each has a recommendation; the design and the tasks are written on it, and the tasks an answer would change are named.

| # | Question | Options | Recommendation | Tasks that change |
| - | -------- | ------- | -------------- | ----------------- |
| U1 | How many runs of a batch go at once when the run says nothing? | (a) one per core of the machine; (b) one (serial) unless `jobs` is given; (c) half the cores | **(a)**. A batch is the case several cores exist for, the results do not depend on the number (SMO-06), and `jobs = 1` or `--jobs 1` is one key away. Each run at once holds one bound circuit, so memory is `jobs` times one run (SMO-07 AC 13) | T24 (the default), T40 (the header line), T49 (the Book's sentence) |
| U2 | Does an optimization have command-line flags, or only its `optimize` key? The host document left it open (B9.1 item 7) | (a) key only: `--sweeps`, `--mc`, `--vary` and `--jobs` are flags, `optimize` is written in `Piperine.toml`; (b) flags too (`--optimize-vary`, `--objective`, `--constraint`, ..) | **(a)**. An optimization names params, objectives and constraints together: it is a problem a project keeps, and six flags would restate one table | T38 (the flag rows), T41 |
| U3 | Which tolerance holds an optimum to its closed form (SMO-14 says 1 %)? `ToleranceContract` is the only place a tolerance is written and has no such class | (a) a new constant `ToleranceContract::OPTIMUM` (relative 1e-2), with SMO-14 as its rationale; (b) hold it to an existing class such as `TF_RATIO` | **(a)**. The 1 % is this spec's approved criterion for a derivative-free search, not a solver accuracy; naming it in the contract keeps the rule that no test writes a tolerance of its own. A Monte Carlo statistic uses the existing `ToleranceContract::STATISTICAL` | T20, T46 |
| U4 | The host document decided one table of request keys that the run table, the flags and the Python keywords are all read from (its Q24), and gave it no owner. Does this feature build it? | (a) no: this feature adds its five keys to the four lists as every feature has, and the table is its own later task (with `host-iii`, which changes the most keys); (b) yes, in phase 0, before any key is added | **(a)**. The table rewrites how all the keys are read; doing it here would put a refactor of `host-analyses`'s keys and of `spec-closure` T407's in this feature's first phase | T14, T16, T35, T36, T38, T42 (they would read the table instead) |

## Problem Statement

A run sweeps one param of a `dc` analysis (`sweep`, `from`, `to`, `step`) and nothing else. `GAPS.md` H2 lists "more than one sweep axis", H7 lists Monte Carlo, optimization, objectives and constraints from `target`s and bounds from `where` (§23.1 rule 5, §23.2), and L61 refuses a sweep of a structural param with `E0803`. The language already states an optimization problem (params with `where`, `target` margins, `require`s); no host reads it. A `target` only reports in `piperine test` (X3), so optimization reads targets in the host.

Three things the loops need do not exist: a compiled design that opens many sessions (today `Session::open` elaborates and loads once per session, and a session runs once), a way to stop a long batch, and a sink a thread can lend. They are this feature's phase 0, which `host-analyses` also builds on.

## Goals

- [ ] Any analysis runs over a grid of params, outer axes first, one leading column per axis.
- [ ] A Monte Carlo run draws params by path from normal or uniform distributions, per instance or globally, reproducibly from a seed whatever the number of threads, and reports each draw's targets and requires and the yield.
- [ ] An optimization varies named params inside the bounds their `where`s give, maximizes the chosen targets, keeps the constraint targets at or above zero and the `require`s passing, and never simulates a candidate that fails a `where`.
- [ ] One compiled design serves every point that shares its structure; independent points run on several cores in bounded memory.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Gradients (`∂(record)/∂p`) and `method = "gradient"` | `gradients`; the method is refused by name until it lands (SMO-11) |
| `run_until`, waits, `force`, `release`, `continue_to`, `analyze_here`, `Session: Send`, the row and progress channels of the sink | `host-iii`; phase 0 leaves room for them and writes none |
| `RunOutcome` itself | `host-analyses`; a point of a batch carries it |
| The one table of request keys (host document Q24) | U4 |
| Measurements over a waveform (overshoot, settling) | MD-66 item 3: host code; an optimization reads `target` records, which the model computes |
| Correlated distributions, a covariance matrix, process corners from a foundry file | Not in §23; a later request |
| Worst-case distance and high-sigma methods | Not in §23 |
| A distributed (cluster) Monte Carlo | Local threads only |
| A `target` failing `piperine test` | X3: a target only reports |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Surface | library types, run keys and flags, Python methods (Q1 (b)) | approved 2026-11-18; host document B4 | y - user |
| Structural params | allowed, compiled once per distinct structure (Q2 (b)) | approved 2026-11-18 | y - user |
| Several objectives | the smallest margin (Q3 (b)); `combine = "sum"` optional | approved 2026-11-18 | y - user |
| Optimizer | derivative-free now; `method = "gradient"` refused by name until `gradients` (Q4 (c)) | approved 2026-11-18; user 2026-12-22 | y - user |
| The axis keys | `sweeps = [{ param, from, to, step }, { param, values = [..] }, { param, from, to, points, scale = "log" }]`, outermost first; the `dc` keys stay the innermost axis of a `dc` run | the `dc` keys keep working unchanged | y - host document B4 |
| Distributions | `normal` (`sigma` or `rel`, mean the param's value), `uniform` with `lo` and `hi`, `uniform` with `sigma` or `rel` around the value | host document B4 (`Distribution`, `Spread`) | y - host document B4 |
| Per instance or global | a path to one instance's param draws for that instance; `<Module>::<param>` with `per = "instance"` draws once per instance of the module, with `per = "global"` once for all of them | §23.1 rule 5 | y - host document B4 |
| Random generator | a counter generator: the value of a draw is a function of the seed, the draw's index and the param's own path, nothing else | SMO-06 under threads; a draw does not move when another param is added to `vary` | y - design |
| A point that fails a `where` | not simulated, reported with the `E0802` message; a failed draw in the yield | §23.1 rule 6 | y - spec |
| Points in parallel | on threads, each on its own session of the shared compiled design; results in index order | host document Q12; ABI §12.2 | y - host document |
| Bounds from `where` | a `where` that is a conjunction of comparisons of the param with constants gives a box; any other `where` is checked by the `set` of each candidate | §23.2 rule 5 | y - spec |
| A verdict | pass or fail; there is no third | §23.2 rule 3, Appendix G (no `maybe`) | y - spec |
| Runs at once | one per core unless `jobs` says otherwise | U1 | n - open (U1) |
| Flags of an optimization | none; the key only | U2 | n - open (U2) |
| Tolerance of an optimum | `ToleranceContract::OPTIMUM`, relative 1e-2 | U3 | n - open (U3) |
| One table of request keys | not built here | U4 | n - open (U4) |

**Open questions:** none that blocks the plan. U1 to U4 of "Questions for the user" wait for the user's answer; each has a recommended default, the plan is written on it, and the tasks an answer would change are named there.

**Implicit-requirement dimensions.** Input validation and bounds: SMO-02, SMO-05, SMO-11. Failure and partial-failure states: SMO-07 (one draw fails, the others go on), SMO-12 (no feasible candidate), SMO-19 (a cancelled batch). Idempotency and retry: SMO-06 (same seed, same results). Auth and rate limits: N/A, a local tool. Concurrency and ordering: SMO-06, SMO-07, SMO-17. Data lifecycle: SMO-07 AC 13 (what a batch holds in memory), SMO-08 (what each draw keeps). Observability: SMO-13, SMO-07 AC 10. External-dependency failure: N/A, no external service. State-transition integrity: SMO-10 (a candidate failing `where` is never simulated).

---

## Already delivered

Nothing of SMO-01 to SMO-16 is delivered. What they stand on is, and is not built again:

| Need | Delivered by | Code | Test |
| ---- | ------------ | ---- | ---- |
| A `set` on the compiled design, derived params recomputed, undone on a refusal | `host-ii` (MD-69) | `Session::set_param`, `crates/piperine-api/src/session.rs` | `crates/piperine-api/tests/host/derived.rs` |
| A `set` checked against the param's `where` (`E0802`) | `host-ii` | `Params::set`, `crates/piperine-api/src/params.rs` | `crates/piperine-api/tests/session/deferred_where.rs` |
| Metadata with each param's `where` text and its structural flag | `host-ii` | `ParamInfo`, `crates/piperine-api/src/metadata.rs` | `crates/piperine-api/tests/session/metadata.rs` |
| The last margin of each `target` kept; a target never fails a run (X3) | `host-ii` | `ApiVerdict::targets`, `crates/piperine-api/src/verdict.rs` | the unit tests of `verdict.rs`; the project `fatal_and_target` of `crates/piperine-cli/tests/projects/` |
| A before-run param is an elaboration input, so a structural value given with the request builds its own structure | `analog-structure` | `StructuralOverrides` in `Session::elaborated` | `crates/piperine-api/tests/params/option_reach.rs` |
| A structural param marked by the checker's stage table | `spec-closure` T224 | `crates/piperine-language/src/types/stage/structural.rs` | `types_modules::structural_params` |
| Calls on different instances may run on different threads; a library has no mutable global state | `device-abi-simplification` | `docs/abi/part_iv_conformance.md` §12.2, §12.4 | the ABI contract tests |
| The class of two random runs compared by their standard errors | `spice-models` | `ToleranceContract::STATISTICAL`, `STATISTICAL_STANDARD_ERRORS` | `crates/piperine-parity` |
| The Python host and its gate | `python-host` (MD-86 to MD-89) | `crates/piperine-python`, `tests/host_surface.tsv` | `test_host_surface.py` |

## Relies on, landing before this feature starts

| Task | What this feature takes from it |
| ---- | ------------------------------- |
| `spec-closure` T396, T400, T415 | the text of Part VIII as amended; a `dc` sweep starts the discrete side once; the records of a `dc` sweep are delivered one group per point, so a `dc` run inside a batch has targets (today a `dc` run with a stream is `P0010`) |
| `spec-closure` T402 | no `at` without time: the fixtures of this feature write their `target`s in a `transient` |
| `spec-closure` T404 | `cover` counted by kind: the verdict of a point reads `require` records by their `kind` field |
| `spec-closure` T406 | a `set` of a param with no device pin that nothing derives from is accepted (H5), so a varied param need not be read by a device |
| `spec-closure` T407 | the run keys `ttol` and `dt_min`: `RUN_KEYS` holds 37 names when this feature adds its five |
| `spec-closure` phase 8b (`where` is the one check form) | the form of `BodyParam::check` the box reader of SMO-10 walks |
| `spice-models` (merged) | no dependency of content; it is the feature in the tree before this one |

---

## User Stories

### P1: The host core ⭐ MVP

**User Story**: As the author of a loop over runs, I want a design compiled once that opens as many sessions as I ask, on any thread, with a sink I lend for one call and a token that stops the work, so that a batch costs one compile and can be stopped.

**Why P1**: every other story and `host-analyses` stand on it (host document B1, B7.3, B7.4; its Q6, Q7, Q10, Q12, Q21).

**Acceptance Criteria**:

1. WHEN a host names `Project`, `Verdict`, `RecordField` or `Held` THEN the system SHALL give the type that was `ApiProject`, `ApiVerdict`, `ApiRecordField` or `ApiHeld`, and no public item SHALL keep the `Api` prefix (SMO-20)
2. WHEN `CompiledDesign::build` is given a project, a request and the compiler settings THEN the system SHALL elaborate, compile (or find in the cache) and load the design once and return a value that is `Send + Sync` (SMO-17)
3. WHEN `CompiledDesign::session` is called any number of times THEN each call SHALL return a session bound to its own circuit without elaborating, printing or calling `rustc` (SMO-17)
4. WHEN two sessions of one compiled design run the same request on two threads at once THEN each SHALL give the table and the records the request gives alone, bit for bit (SMO-17)
5. IF `CompiledDesign::session` is given a request whose `bench`, `top`, `print` or structural param values differ from the ones the design was built with THEN the system SHALL report `P0010` naming the key (SMO-17)
6. WHEN `Session::open` is called THEN the system SHALL give the session `CompiledDesign::build` followed by `session` gives (SMO-17)
7. WHEN `Session::run` is called THEN it SHALL take the sink as `&mut dyn RunSink` for that call only, and SHALL deliver each record to `RunSink::record` as the solver delivers it (SMO-18)
8. WHEN the `CancelToken` of a request is cancelled while its transient runs THEN the run SHALL end between two accepted steps with `Failure::Cancelled` (SMO-19)
9. WHEN the `CancelToken` of a batch is cancelled THEN the batch SHALL start no further point and SHALL return `Failure::Cancelled` after every point it finished has reached the `BatchSink` (SMO-19)
10. The system SHALL list every item this story adds or renames in `host_surface.tsv`, bound to its Python member or as a reviewed exception (SMO-20)

**Independent Test**: one `CompiledDesign` of the Book's RC step opens eight sessions on eight threads; the eight tables are equal to the table of `Session::open` alone.

---

### P1: Sweeps over several axes ⭐ MVP

**User Story**: As a designer, I want an AC or transient run repeated over a grid of params, so that I see a family of curves in one table.

**Why P1**: H2's "more than one sweep axis"; L61.

**Acceptance Criteria**:

1. WHEN a run of any analysis gives `sweeps` THEN the system SHALL run the analysis at every point of the product of the axes, outermost axis first, and give one table with one leading column per axis, named by the param's full path, before the analysis's own columns (SMO-01)
2. WHEN a `dc` run gives `sweeps` and its own `sweep` keys THEN the system SHALL make the `dc` sweep the innermost axis (SMO-01)
3. WHEN an axis gives `values` THEN the system SHALL take them in the order given, each a number, a whole number, a flag or a text read by the param's type (SMO-01)
4. WHEN an axis gives `points` and `scale = "log"` THEN the system SHALL take `points` values evenly spaced in the logarithm from `from` to `to`, both included (SMO-01)
5. The system SHALL give each axis of `sweeps` a repeatable flag `--sweeps <path>=<from>:<to>:<step>` or `--sweeps <path>=<v1>,<v2>,..`, a flag list replacing the key (SMO-02)
6. IF an axis names no param THEN the system SHALL report `E0801` naming it, before anything compiles (SMO-02)
7. IF an axis has no point, a `step` that does not move toward `to`, a `log` scale with a bound not greater than 0, or names a param another axis names THEN the system SHALL report `P0010` naming the axis (SMO-02)
8. WHEN a point's values fail a param's `where` THEN the system SHALL not simulate the point, SHALL hand the `BatchSink` the point with the `E0802` failure, and SHALL go on (SMO-02)
9. WHEN the analysis of a point fails THEN the system SHALL hand the `BatchSink` the point with the failure, go on, and leave the point's rows out of the table (SMO-02)
10. The system SHALL change a non-structural param between points by a `set` on a session of the compiled design, with no elaboration and no `rustc` (MD-18) (SMO-03)
11. WHEN an axis varies a structural param THEN the system SHALL elaborate and compile each distinct structure once, reuse it for every point that has it, and `set` the other params (Q2 (b)) (SMO-03)
12. IF the table of a point has other columns than the table of the first point THEN the system SHALL report that point as failed with `P0010` naming the columns (SMO-03)

**Independent Test**: `ac_rc` swept over `r1.r = 1e3, 2e3, 4e3` gives three families of rows; each family is the rows of the same run with `--param r1.r=<value>`, bit for bit, and agrees with the closed form of the RC low-pass under `ToleranceContract::AC_MAGNITUDE` and `AC_PHASE`.

---

### P1: Monte Carlo ⭐ MVP

**User Story**: As a designer, I want to draw param values from distributions and see each draw's targets and requires and the yield, so that I know how my design behaves across tolerances.

**Why P1**: H7; §23.1 rule 5.

**Acceptance Criteria**:

1. WHEN a run gives `mc = { draws = N, seed = s }` and `vary` THEN the system SHALL run the analysis `N` times, each with the params of `vary` drawn from their distributions, and give one row per draw (SMO-04)
2. WHEN a `vary` entry is `normal` with `rel = r` THEN the system SHALL draw the param from a normal distribution with the param's value as mean and `r` times its magnitude as standard deviation; with `sigma = s`, `s` is the standard deviation (SMO-04)
3. WHEN a `vary` entry is `uniform` with `lo` and `hi` THEN the system SHALL draw the param uniformly in `[lo, hi]`; with `rel = r` or `sigma = s`, uniformly within that distance of the param's value (SMO-04)
4. WHEN a `vary` entry names `<Module>::<param>` with `per = "global"` THEN every instance of that module SHALL receive the same deviate in a draw (SMO-04)
5. WHEN a `vary` entry names `<Module>::<param>` with `per = "instance"` THEN each instance of that module SHALL receive its own draw (SMO-04)
6. IF a `vary` entry names no param or no module, a distribution other than `normal` and `uniform`, or a param another entry names THEN the system SHALL report `E0801` or `P0010` naming the entry (SMO-05)
7. IF `draws` is not an integer of at least 1, `sigma` or `rel` is negative, `lo` is greater than `hi`, `mc` is given without `vary` or `vary` without `mc` THEN the system SHALL report `P0010` naming the key (SMO-05)
8. WHEN two runs give the same source, the same params, the same `seed` and the same `draws` THEN the system SHALL give the same drawn values and the same results, bit for bit, whatever the number of threads (SMO-06)
9. WHEN a param is added to or removed from `vary` THEN the drawn values of every other param SHALL stay the same, bit for bit (SMO-06)
10. WHEN the points of a batch run on several threads THEN the system SHALL hand the `BatchSink` the points in index order and give the rows in that order (SMO-07)
11. IF one draw's analysis fails THEN the system SHALL report that draw as failed with the solver's failure and run the other draws (SMO-07)
12. WHEN a draw fails a param's `where` THEN the system SHALL not simulate it and SHALL report it as failed with the `E0802` failure (SMO-07)
13. WHILE a batch runs with `jobs = J` THE system SHALL hold at most `J` sessions and at most `2 J` finished points not yet handed to the `BatchSink`, whatever the number of points (SMO-07)
14. WHEN a Monte Carlo run completes THEN each row SHALL give the draw index, every drawn value, each `target`'s last margin and each `require`'s verdict, pass or fail (SMO-08)
15. WHEN a Monte Carlo run completes THEN the system SHALL give the yield: the share of draws that ran, in which every `require` passed, no `fatal` was called and every constraint target is at or above zero (SMO-08)
16. WHEN `piperine test` runs a Monte Carlo run THEN the system SHALL fail it when any draw has a failing `require`, a `fatal` or a failure, and print the yield, the targets only reporting (X3) (SMO-08)

**Independent Test**: a divider with two 1 % resistors, 1000 draws, seed 7, gives an output standard deviation that agrees with the closed form `sqrt(2) * 0.01 / 4` of the input under `ToleranceContract::STATISTICAL`; the same run with `jobs = 1` and `jobs = 8` gives the same report.

---

### P1: Optimization ⭐ MVP

**User Story**: As a designer, I want the host to vary my params inside their `where` bounds to maximize my targets while keeping my constraints, so that sizing is a run, not a hand loop.

**Why P1**: H7; §23.2.

**Acceptance Criteria**:

1. WHEN a run gives `optimize = { vary = [paths], objectives = [target names], constraints = [target names] }` THEN the system SHALL search values of the `vary` params that maximize the objectives combined by Q3 while every constraint target's last margin is at or above zero and every `require` passes (SMO-09)
2. WHEN `optimize` gives `combine = "sum"` THEN the system SHALL maximize the sum of the objective margins instead of the smallest (SMO-09)
3. The system SHALL read each varied param's bounds from its `where`, and SHALL give a param with no box bound from its `where` no bound (SMO-10)
4. WHEN a candidate fails a varied param's `where` THEN the system SHALL not simulate it and SHALL rank it below every simulated candidate (§23.2 rule 5) (SMO-10)
5. WHEN the optimization ends THEN the system SHALL give the best feasible values, each objective's and constraint's margin there, the varied params whose best value lies on a bound of their `where`, the number of candidates simulated (those whose run failed included, and counted apart), the number a `where` refused, the iterations taken and the reason it stopped: converged, flat or `max_iterations`; flat in place of converged when every feasible candidate tried, two or more, has the combined objective of the best as a margin is written (**PARA REVISAO**) (SMO-11)
6. IF a name of `objectives` or `constraints` is no `target` an instance of the design writes THEN the system SHALL report `E0801` naming it before any candidate runs; where the design does not say all its targets (an extern device, a search over a structural param), and for a target the first candidate's run does not write, the system SHALL report it after that candidate (**PARA REVISAO**) (SMO-11)
7. IF `optimize` gives `method = "gradient"` THEN the system SHALL report `P0010` saying that the method waits for the feature `gradients` and that the method of today is `nelder-mead` (SMO-11)
8. IF `optimize` names no `vary` param, no objective, a `vary` param that is not an `f64`, or a param twice THEN the system SHALL report `P0010` naming the key (SMO-11)
9. IF no candidate tried is feasible THEN the system SHALL end with a failure naming the constraint with the most negative margin at the best candidate (SMO-12)
10. WHEN a candidate's run fails, or writes NaN for the margin of an objective or a constraint, THEN the system SHALL rank it below every candidate that ran and go on, the second failing by name: `the margin of `<name>` is NaN` (**PARA REVISAO**) (SMO-12)
11. WHEN an optimization runs THEN the system SHALL hand the `BatchSink` one point per candidate with its values, and the command line SHALL print one line per candidate with its values and margins (SMO-13)
12. WHEN the optimization of the RC low-pass `size_rc` maximizes its target `bw_margin` under its constraint `area_margin` THEN the system SHALL reach the closed-form optimum `r = 1e4`, `c = 1e-9` within `ToleranceContract::OPTIMUM` (SMO-14)

**Independent Test**: `piperine run size_rc` prints the closed-form `r` and `c` within 1 %.

---

### P3: Yield optimization

**User Story**: As a designer, I want to optimize the yield of a Monte Carlo run, so that I center a design (§23.2's "yield" row).

**Why P3**: the last row of §23.2's table; it composes SMO-04 and SMO-09.

**Acceptance Criteria**:

1. WHEN `optimize` gives `objective = "yield"` and the run gives `mc` THEN the system SHALL maximize the Monte Carlo yield of SMO-08 over the `vary` params of `optimize`, with the same seed, and so the same deviates, at every candidate (SMO-15)

**Independent Test**: a comparator whose threshold has a random offset centers its threshold param: the yield at the best candidate is at least the yield at the start and agrees with the closed form at the center under `ToleranceContract::STATISTICAL`.

---

### P2: The Python host

**User Story**: As a Python user, I want the three loops as methods of a project, so that a notebook runs what the command line runs.

**Why P2**: MD-88: the Rust host is the contract and the Python host has every item of it.

**Acceptance Criteria**:

1. WHEN a Python host calls `Project.sweep`, `Project.monte_carlo` or `Project.optimize` with a run's name THEN the system SHALL return the table or the report the Rust type of the same name returns for the same request (SMO-21)
2. WHEN a batch fails in Python THEN the system SHALL raise the exception of the `Failure` variant, `Failure::Cancelled` as `CancelledError` (SMO-21)
3. WHEN `KeyboardInterrupt` arrives while a batch runs THEN the system SHALL cancel the batch's token and raise `KeyboardInterrupt` once the batch has returned (SMO-21)

**Independent Test**: `test_batches.py` runs the divider Monte Carlo and compares its report with the values the Rust test pins.

---

### P3: The documents

**User Story**: As a reader of the Book and `GAPS.md`, I want sweeps, Monte Carlo and optimization shown.

**Why P3**: no behavior depends on it.

**Acceptance Criteria**:

1. WHEN this feature merges THEN the Book SHALL show a two-axis sweep, a Monte Carlo run and an optimization, each a listing held to the binary, in Rust, Python and the command line (SMO-16)
2. WHEN this feature merges THEN `GAPS.md` SHALL no longer list H7, L61 nor H2's "more than one sweep axis", SHALL list `method = "gradient"` with the owner `gradients`, and MD-18 SHALL say what Q2 decided (SMO-16)
3. WHEN this feature merges THEN Appendix C of `docs/spec` SHALL list the run keys `sweeps`, `mc`, `vary`, `optimize` and `jobs` (the one place run keys are named), `docs/spec/part_viii_host.md` SHALL cite that list in its table of session options, and its Python sketches SHALL be the calls of SMO-21 (SMO-16)

**Independent Test**: `cargo test -p piperine --test book host::` and `cargo test -p piperine-repository-guards --test documentation`.

---

## Edge Cases

- WHEN `sweeps` and `mc` are both given THEN the system SHALL run the Monte Carlo at every sweep point, the sweep outermost, with the same deviates at every point (SMO-04).
- WHEN a `vary` entry and `params` name the same param THEN the system SHALL draw around the value `params` gives (SMO-04).
- IF `optimize` and `mc` are given without `objective = "yield"`, or `optimize` and `sweeps` are both given THEN the system SHALL report `P0010` naming the two keys (SMO-11).
- WHEN a normal draw lands outside a box bound THEN the system SHALL treat it as a draw that fails its `where`, not clip it (SMO-07).
- WHEN every draw of a run fails its `where` THEN the system SHALL give a yield of 0 and a report with every draw failed (SMO-08).
- WHEN a drawn or swept param is structural THEN the system SHALL build one design per distinct value, one build at a time (SMO-03).

---

## Differences from the 2026-11-18 text

| Where | Was | Is | Why |
| ----- | --- | -- | --- |
| Whole spec | prose names (`mc`, `vary`) and no types | the types of host document B4: `Sweep`, `SweepAxis`, `MonteCarlo`, `Vary`, `Distribution`, `Spread`, `DrawScope`, `Optimize`, `Combine`, `Method`, `Objective`, `BatchOptions`, `BatchSink`, `MonteCarloReport`, `DrawOutcome`, `DrawResult`, `OptimizeReport` | the host document is the decided shape |
| New story "The host core" (SMO-17 to SMO-20) | "each on its own session over the same compiled library" assumed | `CompiledDesign`, the borrowed `RunSink`, `CancelToken`, the names without `Api` | host document B9: the sentence asks for `CompiledDesign`; the coordinator gave this feature the shared core |
| Monte Carlo AC 12, AC 13; Optimization AC 8 | a verdict "pass, fail or unknown"; a record with `maybe = true` | pass or fail | `explicit-unknowns` removed `maybe` (Appendix G; §23.2 rule 3: "there is no third verdict"). `CheckVerdict` has two values, not the three of the host document |
| Optimization AC 6 | `E0809` for a `vary` param with no gradient under `method = "gradient"` | `P0010` refusing the method by name | `gradients` is not built; user, 2026-12-22 |
| Optimization AC 4 | stopped: converged, `max_iter`, no progress | converged or `max_iterations` | "no progress" is what the search's convergence test already says; the key is `max_iterations` as in the host document |
| Distributions | `uniform` with `lo`, `hi`, "or `rel` around the value" | the same, as `Distribution::Uniform` and `Distribution::UniformAround` | host document B4 |
| `BatchSink::point`, `SweepAxis::Values` | values as `f64` in the host document's sink; the point's `Table` | `HostValue` in both; the sink is handed a `PointResult` (the table and the point's `RunOutcome`) | an axis of a structural param holds whole numbers and variant names (Q2 (b)); an `f64` holds neither. `DrawOutcome::values` stays `f64`: a draw is a real. A point run with `fourier` (`host-analyses`) would otherwise compute its Fourier tables and lose them |
| `Optimize` | no field for the objective kind | `objective: Objective` | the host document declares `Objective` for SMO-15 and gives it no place |
| `RunSink` | `row`, `record` and `progress` | `record` now; `row` and `progress` are added by `host-iii` as methods with an empty default | the coordinator's scope for phase 0: what the two features need. A method with a default is added without breaking a sink written today |
| A cancelled `Session::run` | `Stop { reason: Cancelled }`, resumable | `Failure::Cancelled` from `run`; `Stop` arrives with `run_until` | `run_until` is `host-iii`'s; `run` runs to the end or fails |
| New ACs | none on a failed sweep point, on columns that differ, on duplicates, on memory | Sweeps AC 9 and AC 12, Monte Carlo AC 9 and AC 13, Optimization AC 8 and AC 10 | host document Q16 (a failed point is a value); the user's request of 2026-12-22 for the memory bound and the reproducibility design |
| New story "The Python host" (SMO-21) | "Python later" | `Project.sweep`, `monte_carlo`, `optimize` | `python-host` is delivered; MD-88 |
| Independent tests | "within 5 %", "within 1 %", `cargo test -p piperine-cli --test book --test docs` | `ToleranceContract::STATISTICAL`, `OPTIMUM`; `cargo test -p piperine --test book` | CLAUDE.md: tolerances only in the contract; the Book's tests live in `tests/book/` |
| Dependencies | `host-ii` and `msl-fixes` S5 "in flight" | delivered; see "Already delivered" and "Relies on" | they merged |
| Header | "V1 position: 10" | after `spice-models`, beside `host-analyses` | user, 2026-12-22 |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| SMO-01 | P1: Sweeps | 2 | Pending |
| SMO-02 | P1: Sweeps | 2 | Pending |
| SMO-03 | P1: Sweeps | 2 | Pending |
| SMO-04 | P1: Monte Carlo | 2 | Pending |
| SMO-05 | P1: Monte Carlo | 2 | Pending |
| SMO-06 | P1: Monte Carlo | 2 | Pending |
| SMO-07 | P1: Monte Carlo | 2 | Pending |
| SMO-08 | P1: Monte Carlo | 2 | Pending |
| SMO-09 | P1: Optimization | 2 | Pending |
| SMO-10 | P1: Optimization | 2 | Pending |
| SMO-11 | P1: Optimization | 2 | Pending |
| SMO-12 | P1: Optimization | 2 | Pending |
| SMO-13 | P1: Optimization | 2 | Pending |
| SMO-14 | P1: Optimization | 2 | Pending |
| SMO-15 | P3: Yield optimization | 2 | Pending |
| SMO-16 | P3: The documents | 2 | Pending |
| SMO-17 | P1: The host core | 0 | Pending |
| SMO-18 | P1: The host core | 0 | Pending |
| SMO-19 | P1: The host core | 0 | Pending |
| SMO-20 | P1: The host core | 0 | Pending |
| SMO-21 | P2: The Python host | 2 | Pending |

**Coverage:** 21 total, 21 mapped to tasks.

## Gaps closed

| Gap | What | Requirements |
| --- | ---- | ------------ |
| H2 | more than one sweep axis | SMO-01 to SMO-03 |
| L61 | a sweep of a structural param | SMO-03 |
| H7 | Monte Carlo | SMO-04 to SMO-08 |
| H7 | optimization | SMO-09, SMO-11 to SMO-14 |
| H7 | objectives and constraints from `target`s | SMO-09, SMO-12 |
| H7 | bounds from `where` | SMO-10 |
| H7 / §23.2 | yield | SMO-08, SMO-15 |
| PYH-09.2, PYH-13.2 | the loops and the interrupt in Python | SMO-21 |

## Dependencies

| Depends on | For |
| ---------- | --- |
| `spec-closure` (to its end) | the tasks of "Relies on"; the tree this feature branches from |
| `spice-models` (merged) | the order the user gave |
| `gradients` (spec) | `method = "gradient"` only; refused by name until then |
| `host-analyses` (planned beside this one) | `RunOutcome`, created by its phase 1, which lands after this feature's phase 1 and before its lanes (T22 reads it); it builds on this feature's phase 0 and shares the files `design.md` names |

## Sources

- `GAPS.md` H2, H7, L61; X3.
- `docs/spec/part_viii_host.md` §23 (session options), §23.1 rules 5 to 7 and 12, §23.2 rules 1 to 6; `docs/spec/appendix_g_scope.md` (no `maybe`).
- `docs/abi/part_iv_conformance.md` §12 (threading).
- The host document "Piperine Host: AS-IS e TO-BE", v2 of 2026-12-10: B1, B4, B7, B8, B9, B10 (Q6, Q7, Q10, Q12, Q14 to Q17, Q21, Q24).
- `.specs/STATE.md` MD-18, MD-65 (item 3), MD-66, MD-69, MD-88.
- `crates/piperine-api/src/{request.rs,session.rs,verdict.rs,record.rs}`, `crates/piperine-transpile/src/compiled.rs`, `crates/piperine-solver/src/protocol/sink.rs`, read at `63dd30971`.

---

## Success Criteria

- [ ] The divider Monte Carlo matches its closed form; the RC sizing reaches its closed-form optimum.
- [ ] A Monte Carlo report is the same bit for bit with one thread and with eight.
- [ ] A batch of 400 draws holds no more memory than one of 100 beyond its report.
- [ ] A swept run changes no existing run's output.
