# Host Improvements Specification

**Status**: Specified + Designed 2026-12-10; tasks pending (written before execution)

**Approved**: pending. The user has not approved this spec. The binding decisions are the user's (Q2, Q19, Q21); the rest is delegated and listed under "AFK decisions" for review.

**Supersedes**: `host-iii`, `host-analyses`, `sweeps-montecarlo-optimization`, `gradients` and `live-param-defaults` (ROADMAP "host improvements"). Their requirement ids (HIII, HAN, SMO, GRD) are cited below as the origin of each requirement; the old specs are no longer the text of record.

**Refine before tasks.** `interpreter-removal` and `front-end-scaling` run first and change the API (`Backend`, the build path). `tasks.md` is written right before execution, against the code of that day. Every type and signature named here is re-read then.

**Size**: Complex. Seven merges, about 170 tasks (design.md, "Phase outline").

## Problem Statement

The host of today is a one-shot run request: open a `Session`, schedule every action before the run, call `run` once, receive a `Table`. Everything the roadmap asks of the host next needs a live session that suspends, lets the host look and act, and continues: waits, `force`, continued transients, sweeps, Monte Carlo, optimization and gradients. Five planned features covered this. They were written before `code-clarity`, `device-abi-simplification` and `digital-performance`, they overlap, and they all need the same API change first.

This feature merges the five into one. It cuts the API once (names, `CompiledDesign`, the session state machine, one action form, a borrowed read-only sink), then lands each capability as a merge of its own.

## Goals

- [ ] One API break, in the first merge. No later merge breaks a host written against it.
- [ ] Pull controls, push observes: `run_until(waits) -> Stop` is the only way a run advances; every action that changes the simulation is taken while the run is stopped; `RunSink` is read-only.
- [ ] A design compiles once (`CompiledDesign`) and opens any number of sessions with no second `rustc`.
- [ ] A Rust and a Python host wait, read, force, release, continue a transient and switch analysis at its last instant.
- [ ] S-parameters, Fourier, distortion from the steady state and operating-point variables run from the library, a run key and a flag.
- [ ] Sweeps over several axes, Monte Carlo and optimization are library types whose run keys are the shell.
- [ ] `∂(record)/∂p` by forward sensitivities, with a named diagnostic where no gradient exists.
- [ ] A param default that reads a param follows that param after `open`.
- [ ] Every public Rust item has its Python member or a reviewed exception in `host_surface.tsv`, in the same merge.

## Out of Scope

| Feature | Reason | Owner |
| ------- | ------ | ----- |
| A `force`, a wait, a read or a continuation from the command line or the manifest | Q23, X8: a bench in MSL is the command line's stimulus | none; decided |
| A REPL, `piperine mc` and `piperine optimize` commands | Q14 (b), Q23 (a) | `cli-packages` (H10) for the REPL |
| Waiting on the model's own reactions by name | §21 gives a reaction no path; a naming rule comes first | `spec-closure` |
| Sensitivity lanes on real nets in the device ABI | Q18 (c): the ABI stays 1.0 here | a later ABI 1.1 feature, unscheduled |
| `.disto` (Volterra) distortion | needs second and third partials in the ABI (`host-analyses` Q2 (b)) | a later ABI feature, unscheduled |
| Adjoint sensitivities along a transient | Q19: forward | none; decided |
| Continuing a transient from a session that was closed | the live session keeps the solver; nothing persists a session (AFK-5) | none; reopen and rerun |
| Manifest keys and flags for `fusion`, `fusion_mode`, `time_point_rule` | MD-91 D2 | `fusion-widening` |
| Widening fusion to members the host reaches | AFK-1 excludes them by name | `fusion-widening` (V20 to V25) |
| `pss` of a design with an absolute-time `transition` (H15), periodic small-signal | not host surface | `periodic-small-signal` |
| `add`, `remove`, `tree`, `update`, `--locked`, `--offline`, plugins, ngspice raw output, terminal or PNG plot (H10); a root file whose stem is a keyword (H18) | package tooling | `cli-packages` |
| A top with a continuous port other than a node port with a host source | `params-and-io` settled the host source; nothing new here | none |
| The buck's scenarios S2 to S10 as tests of record | delivered on the Rust host | `buck-scenarios` |
| A composite column written as the run goes (V18) | `digital-performance` follow-up | `digital-performance` follow-up (T70) |
| Public items and sites in the metadata (H4, first part) | not asked by any of the five specs | unowned; stays in `GAPS.md` H4 |
| Real-time streams and a GUI | not in v1 (ROADMAP) | after the core and plugins |

---

## Sources

- The modelling document "Piperine Host: AS-IS e TO-BE", artifact `dca6fdff-9681-44a5-aaa2-1f6d8205bf1b`, version `1796854561-0440` (v2, 2026-12-10): Part A (as-is), Part B (to-be), section D (Q1 to Q26, all decided), B9 (the to-fix list) and B9.1 (the open list).
- The user, 2026-12-10, through the orchestrator: Q2 (pull controls, push observes), Q19 (forward sensitivities; fix the ROADMAP's "adjoint"), Q21 (no `Api` prefix). Every other Q follows the document's recommendation, by the user's delegation.
- The orchestrator, 2026-12-10, on B9.1: AFK-1 to AFK-4 below.
- The superseded specs: `.specs/features/{host-iii,host-analyses,sweeps-montecarlo-optimization,gradients}/spec.md` (each approved 2026-11-18: "Sobre as open questions, vou de aceito todas ok?").
- `docs/spec/part_viii_host.md` §23, §23.1 to §23.3; `docs/spec/part_v_execution.md` §15, §16.3, §16.4; `docs/spec/part_vi_io.md` §21; `docs/spec/part_ii_carriers.md` §8.1.2, §8.1.16.
- `docs/abi/part_iv_conformance.md` §12 (threading).
- The code of `feature/digital-performance-refine` at `f7aed7c08`: `crates/piperine-api`, `crates/piperine-cli`, `crates/piperine-python`, `crates/piperine-plan/src/fusion/exclusion.rs`, `crates/piperine-solver`, `crates/piperine-transpile`.
- `.specs/STATE.md` MD-18, MD-20, MD-65, MD-66, MD-69, MD-86 to MD-91; `GAPS.md` H1 to H19, L61, V18 to V25.

## Facts checked

Each was an open point of B9.1. Read in code or spec, not assumed.

| # | Question | Finding | Evidence | Consequence |
| - | -------- | ------- | -------- | ----------- |
| F1 | Q12: can one loaded device library host instances on different threads? Is `CompiledDesign: Sync` sound? | Yes, by contract and by what the types hold. The ABI allows calls on different instances on different threads at the same time, forbids mutable global state in a library, and makes a shape, a library and a device type immutable and readable from any thread. The caller serializes calls on one instance. No type asserts `Send` or `Sync` for the compiled design today, and `Session` is not `Send` | `docs/abi/part_iv_conformance.md` §12.1 to §12.4. `piperine-abi/src/raw/library.rs:142-144` (`RawDeviceType: Send + Sync`), `caller.rs:251-258` (`Inner`, `CallBuffers`), `raw/views.rs:93-104`. Generated statics are `OnceLock` (`piperine-transpile/src/print/library.rs:122-123`, `print/fused/unit.rs:651`). No `static mut` and no `thread_local` in `piperine-transpile`, `piperine-numbers` or `piperine-interpreter`. `Ir`'s memo is a `OnceLock` (`piperine-ir/.../dependencies/results.rs:11`). Not `Send` today: `Rc<RefCell<..>>` in `piperine-solver/src/analyses/adapters.rs:57,601-622`, `Rc<HashMap>` in `piperine-analog-solver/src/tolerances.rs:65,69`, `piperine-api/src/session.rs:126`, `recorder.rs:415` | `CompiledDesign: Send + Sync` is sound: HIM-02 asserts it at compile time. `Session: Send` needs the `Rc`s named here replaced (HIM-05). One point stays unverified and is a design risk: a function value (`Rc<dyn Fn>`, `runtime/real.rs:9`) held in an instance's state would break the `unsafe impl Send` of the caller |
| F2 | Q20: is a default that reads a param structural today (`E0803`), or only not recomputed? | Structural. A param read by another param's default is classified as a key param, the default is folded to a constant per placement, and a `set` of the read param after `open` is refused with `E0803` | `piperine-language/src/elaboration/structure/structural.rs:383-391` (`classify_folded_param_keys` adds `params_read_by_defaults`), `structure/body.rs:270-278` ("a default that reads earlier params reads key params only, which the body fixes (§8.1.16)"), `piperine-api/src/session.rs:179-182` (`refuse_structural`), `GAPS.md` L61 ("a reached param") | Live defaults (merge 6) must first stop classifying a param as a key param for the sole reason that a default reads it, then put the default into the `DerivePlan` (HIM-48). `E0803` is narrowed, not removed |
| F3 | HIII-11: what is the state of `solver-hygiene` HYG-04 and HYG-13? | Both delivered and on `main`. `Reentry { EveryStep, LastStep }` and `with_reentry` exist; a re-entry from a recorded step equals the continuous run bit for bit; the checks C9 to C13, C66 and C67 pass and the Verifier judged each one "yes". `piperine-api` does not call it | `piperine-solver/src/analyses/transient/options.rs:16-23,129`, `analyses/transient.rs:450-500`, `tests/transient/transient_reentry.rs`; `.specs/features/solver-hygiene/proofs.md:18-22,75-76`, `verification.md:60-64,117-118`; `GAPS.md` ("V1 to V11, V14 and V15 closed in `solver-hygiene`") | The dependency of `host-iii` is met. A continuation on a live session needs no re-entry: the session keeps the suspended solver, which is exact by construction (HIM-21). A captured step belongs to one binding of the circuit (`check_reentry_binding`), so a closed session cannot hand its state to a new one: scoped out (AFK-5) |

Two smaller findings from the same reading:

- §23.2 rule 3 says a `require` record is a pass or a fail and "there is no third verdict". No `maybe` field exists in the code or in `docs/spec/`. The `CheckVerdict::Unknown` of the document's B4 sketch and the `maybe = true` criteria of SMO-08 and SMO-12 are dropped: a verdict is `Pass` or `Fail`.
- `known_or` was removed by `explicit-unknowns` (Appendix G: it no longer resolves, `E0161`). GRD-09 AC 8 is rewritten as §23.3 rule 4g: a `Logic` or an `Option` carrier has no sensitivity.

## AFK decisions

Each row: **AFK decision 2026-12-10, approved by the orchestrator, for the user's review.** AFK-1 to AFK-4 are the orchestrator's, on the document's open list B9.1. AFK-5 to AFK-9 were taken while writing this spec, on points the document left open, each the cheapest option consistent with the decided ones.

| # | Point | Decision | Why |
| - | ----- | -------- | --- |
| AFK-1 | Fusion under `force`, `read` of internal nodes, and change-waits (B9.1 item 1, V22) | A path the host forces, reads or waits on must be named before the run. The members that own a named net are excluded from fusion by a named exclusion reason, as `ParamCondition` is; the rest stays fused | Keeps what `digital-performance` gained; a run that reaches nothing pays nothing |
| AFK-2 | One feature or five (B9.1 item 5) | One feature. The API break (Q5, Q6, Q21, `CompiledDesign`, the state machine) is the first merge. The capabilities follow: live session, analyses, batches, gradients, live defaults. The five old folders are marked superseded | One break, not five |
| AFK-3 | Gradients at the operating point (B9.1 item 6) | The API semantics are forward. An internal DC adjoint is allowed as an implementation detail when it gives the identical result | Q19 fixes the semantics; the existing adjoint is the cheap case for many params |
| AFK-4 | A flag for `optimize` (B9.1 item 7) | `optimize` is a manifest key only. It gains a flag only if the Q24 key table yields one. It does not: the table gives a flag to a key whose value is one scalar or one repeatable `name=value`, and `optimize` is a table | No hand-written flag parser for one key |
| AFK-5 | Continuation after a closed session (B9.1 item 4) | Out of scope. `continue_to` works on a live `Finished` session only | F3: exact by construction on a live session; a captured step is bound to its circuit binding |
| AFK-6 | How a fused-private path is named (AFK-1 in detail) | By a host-only request field, `reach`, read at build, because the fusion plan is fixed when the library is compiled. `Session::forceable` (Q4) stays the `Ready`-state call for a node and for a carrier no fused unit owns. An unnamed fused-private path is refused by name | The units are printed from the fusion plan (`piperine-transpile/src/compiled.rs`); a session cannot change it |
| AFK-7 | Cancelling an analysis that has no time (`op`, `dc`, `ac`, ...) | The token is checked between sweep points; the run returns `Failure::Cancelled` and the session goes back to `Ready` with nothing changed. Only a transient suspends | Q10 says a session cancel is resumable; an analysis with no instants has no instant to suspend at |
| AFK-8 | Where the Python async layer lands (Q13: later, owned by this feature) | The last merge of the feature (merge 7), pure Python over `run_until`, priority P3 | Q13 asks for it after the synchronous contract |
| AFK-9 | Codes for the new refusals | Implementation codes `P0012` to `P0016`, as `host-iii` approved ("an implementation code `P00xx` assigned in design"). Promoting them to `E08xx` is a spec amendment left to the user (amendment S-9) | `docs/spec/` gives the host `E0801` to `E0811` only |

---

## Assumptions & Open Questions

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| Pull or push | Pull controls, push observes | Q2 | y - user, 2026-12-10 |
| Gradient method | Forward sensitivities | Q19 | y - user, 2026-12-10 |
| The `Api` prefix | Dropped | Q21 | y - user, 2026-12-10 |
| Q1, Q3 to Q5, Q7, Q8, Q12, Q14 to Q18, Q20, Q22 to Q26 | The document's recommendation for each | user delegated | n - orchestrator, delegated |
| Q6, Q9, Q10, Q11, Q13 | As the orchestrator derived from Q2 | follow from Q2 | n - orchestrator, delegated |
| AFK-1 to AFK-9 | As the table above | cheapest option consistent with the decided ones | n - AFK, for the user's review |
| A suspended run's host actions | An action taken at `Suspended(t, n)` with `At::Now` is due at `(t, n + 1)` | §23.1's first resolution | y - spec |
| §16.4 open points | G.33: `analysis(Static)` is false. G.34: no commit of the analysis survives. G.35: no continuation after `finish` | `host-iii` Q4, approved 2026-11-18 | y - user, 2026-11-18 |
| What a host waits on | A carrier's change, an edge, an equality, a record, a time, a host-armed crossing | `host-iii` Q2 (c), approved; `Equals` added by Q3 | n - orchestrator, delegated |
| S-parameter ports | Run keys `ports` and `z0` | `host-analyses` Q1 (a), approved | y - user, 2026-11-18 |
| Distortion | Fourier of the steady state; `analysis = "disto"` refused | `host-analyses` Q2 (b), approved | y - user, 2026-11-18 |
| A `require` verdict | `Pass` or `Fail`; no `Unknown` | §23.2 rule 3; no `maybe` field exists | y - spec |
| `StopReason` variants | Five: `Wait`, `StopTime`, `RunEnd`, `Finish`, `Cancelled` | The document's sketch used `StopTime` for two different ends; the split makes the next state readable from the reason | n - design refinement |
| `run_until` with no wait and no stop | Runs to the run's own stop | The v2 document (B2: `run = run_until(&[], None, sink)`); it replaces `host-iii`'s refusal | n - orchestrator, delegated |
| `analyze_here` analyses | `op`, `dc`, `ac`, `noise`; any other is refused by name | `host-iii` HIII-12; `noise` exists since `analog-operators` | n - planner |
| New parity constants | `ToleranceContract` gains an S-parameter, a Fourier and a `GRADIENT` constant, each with its rationale | approved in the superseded specs; `ToleranceContract` is the only place a tolerance is written | y - user, 2026-11-18 |
| The interpreter backend | Every criterion that names it is conditional on its existence | `interpreter-removal` runs first | n - planner |

**Open questions:** none - all resolved or logged above.

**Implicit-requirement dimensions.** Input validation and bounds: HIM-04 AC 6 to 9, HIM-15 AC 8, HIM-27 AC 4 to 8, HIM-33 AC 6 and 7, HIM-35 AC 6 and 7. Failure and partial-failure states: HIM-03 AC 5 and 6, HIM-14 AC 7, HIM-36, HIM-44. Idempotency, retry and duplicates: HIM-18 AC 4 (a second force replaces the first), HIM-49 AC 4 (`unset` of a tracking param changes nothing), HIM-02 AC 2 (a second session costs no build). Auth boundaries and rate limits: N/A because the host is a local library. Concurrency and ordering: HIM-02 AC 4 and 5, HIM-05 AC 6, HIM-14 AC 5, HIM-35 AC 8 and 9, HIM-40. Data lifecycle: HIM-21 AC 6 (rows of a continuation append), HIM-06 AC 4 (the outcome of a failed run). Observability: HIM-05 (rows, records, progress), HIM-18 AC 5 (`force` on `log`), HIM-20 AC 3 (the fusion report names each exclusion). External-dependency failure: N/A because no external service is called; `rustc` failure is today's `Failure::Backend`, unchanged. State-transition integrity: HIM-03, HIM-17, HIM-21 AC 3 and 4, HIM-22 AC 5.

---

## User Stories

Requirements are grouped by merge. Each merge is releasable alone and leaves `main` green. Ids are `HIM-NN`; a criterion is cited as `HIM-NN AC k`.

### Merge 1: the API cut

No new capability. Every run of today gives the same bytes through the new names.

#### P1: Names without the prefix (HIM-01) ⭐ MVP

**User Story**: As a host author, I want `Project`, `Verdict` and `RecordField`, so that the Rust names read like the Python ones.

**Why P1**: Q21, the user's decision.

**Acceptance Criteria**:
1. The system SHALL export `Project`, `Verdict` and `RecordField` from `piperine-api` and from the root package `piperine`.
2. The system SHALL name `Held` the type that is `ApiHeld` today and keep it crate-private (HIM-07).
3. The system SHALL export none of `ApiProject`, `ApiVerdict`, `ApiRecordField` and `ApiHeld`, under any alias.
4. WHEN the workspace is searched for the four old names THEN the system SHALL hold none outside `.specs/` and delivery history.

**Independent Test**: the root-surface test lists the three exported names and fails on any old one.

#### P1: A design compiled once (HIM-02) ⭐ MVP

**User Story**: As a host author, I want to build a design once and open many sessions on it, so that a loop never pays a second `rustc`.

**Why P1**: Q7; batches stand on it.

**Acceptance Criteria**:
1. WHEN a host calls `CompiledDesign::build` THEN the system SHALL check, elaborate, plan, compile or find in the cache, and load the design once.
2. WHEN a host calls `CompiledDesign::session` THEN the system SHALL give a `Ready` session with no elaboration, no `rustc` and no second load of the library.
3. WHEN a host calls `Session::open` THEN the system SHALL give the session `CompiledDesign::build` followed by `session` gives.
4. The system SHALL make `CompiledDesign` `Send + Sync`, held by a compile-time assertion.
5. WHEN two sessions of one `CompiledDesign` run at the same time on two threads THEN the system SHALL give each the table and records it gives alone.
6. IF `session` is given a spec that differs from the build's in the bench, the top, the backend, a structural param or `reach` THEN the system SHALL refuse with `P0010` naming the key.
7. WHEN the last session and the last handle of a `CompiledDesign` are dropped THEN the system SHALL drop every circuit before the loaded library.

**Independent Test**: one build, two sessions with two values of a non-structural param; the compiler is invoked once and the two tables differ as the param says.

#### P1: The session is a state machine (HIM-03) ⭐ MVP

**User Story**: As a host author, I want the session to say which state it is in and to refuse by name what that state does not allow.

**Why P1**: Q1; replaces `circuit: Option<CircuitInstance>` as hidden state.

**Acceptance Criteria**:
1. The system SHALL give every session exactly one of the states `Ready`, `Running`, `Suspended`, `Finished` and `Failed`, read by `Session::state`.
2. WHEN a session is opened THEN the system SHALL put it in `Ready`.
3. WHEN `run` returns a table THEN the system SHALL put the session in `Finished`.
4. IF `run` is called on a session that is `Finished` THEN the system SHALL refuse with `P0012` naming `run`, the state and `continue_to`.
5. IF an analysis fails THEN the system SHALL put the session in `Failed`, keep the failure, and return it.
6. IF any method that runs or acts is called on a `Failed` session THEN the system SHALL refuse with `P0012` naming the kept failure.
7. WHILE a session is `Failed` or `Finished` the system SHALL still answer `metadata`, `outcome`, `table` and `state`.
8. The system SHALL declare `Suspended` in merge 1 and reach it only from merge 2 on.

**Independent Test**: a session run twice gives `P0012`, not `Failure::Backend("already run")`.

#### P1: One form of action (HIM-04) ⭐ MVP

**User Story**: As a host author, I want `set` and `drive` to take a value and a time as data, so that the method name does not encode the value's type.

**Why P1**: Q5 (a).

**Acceptance Criteria**:
1. WHEN a host calls `set(path, value, at)` with a real value THEN the system SHALL do what `set_at` does today for that time.
2. WHEN a host calls `set(path, HostValue::Text(..), At::Start)` THEN the system SHALL do what `set_text` does today.
3. WHEN a host calls `drive(port, value, at)` on a discrete `in` port of the top THEN the system SHALL do what `drive` does today, a `HostValue::Pattern` doing what `drive_pattern` does.
4. WHEN a host calls `drive(port, HostValue::Real(v), At::Time(t))` on a node port that has a host source THEN the system SHALL do what `source_at` does today.
5. The system SHALL export none of `set_at`, `set_text`, `drive_pattern` and `source_at`.
6. IF an action names a path outside the metadata THEN the system SHALL refuse with `E0801` naming the path and change nothing.
7. IF an action gives a value of the wrong type, or one that fails the param's `where` THEN the system SHALL refuse with `E0802`, or `E0317` for a leaf, and change nothing.
8. IF an action gives `At::Time(t)` with `t` before the session's current time or after the run's stop THEN the system SHALL refuse with `E0806` naming the action.
9. IF a `Pattern` has a character outside `0`, `1`, `x`, `z` or a length other than the port's THEN the system SHALL refuse with `E0702`.
10. WHILE a session is `Ready` the system SHALL read `At::Now` as `At::Start`.
11. The system SHALL keep `source` and `subscribe` with today's behaviour and codes.

**Independent Test**: `host_actions.rs` rewritten with `HostValue` and `At` records the same edge at 1 µs.

#### P1: A borrowed, read-only sink (HIM-05) ⭐ MVP

**User Story**: As a host author, I want to lend the run a sink for the duration of one call, and to receive rows, records and progress on it.

**Why P1**: Q2 (push observes), Q6, Q9, Q11.

**Acceptance Criteria**:
1. The system SHALL take the sink of a run as `&mut dyn RunSink`, borrowed for that call only.
2. The system SHALL give `RunSink` three methods, `row`, `record` and `progress`, each with an empty default.
3. The system SHALL pass no method of `RunSink` a handle on the session.
4. WHEN a row of the run's table is produced THEN the system SHALL call `row` with its cells, in table order, before the run returns.
5. WHEN the solver delivers a record THEN the system SHALL call `record` in delivery order, as `RecordSink::record` is called today.
6. WHEN a transient accepts a step THEN the system SHALL call `progress` with the simulated instant, the run's stop and the count of accepted steps, never a fraction.
7. The system SHALL make `Verdict` a `RunSink`.
8. The system SHALL make `Session` `Send`, held by a compile-time assertion.
9. WHERE a run gives `table_file` or `record_file` the system SHALL write them through library sinks with the bytes they have today.
10. The system SHALL export no `RecordSink`.

**Independent Test**: a sink that counts rows sees as many as the returned table has; the Book's chapter 1 listing compiles with `&mut verdict`.

#### P1: One place for what a run leaves (HIM-06) ⭐ MVP

**User Story**: As a host author, I want every result beside the table in one typed value.

**Why P1**: Q8 (b); Fourier and gradients land there later.

**Acceptance Criteria**:
1. WHEN a session has run THEN the system SHALL give a `RunOutcome` holding the noise report, the transient statistics, the run timing and the fusion report, each absent when the run made none.
2. The system SHALL export none of `Session::noise_report`, `statistics`, `run_timing` and `fusion_report`.
3. WHEN `run` returns THEN the system SHALL still return the `Table`.
4. IF a run fails THEN the system SHALL keep in the outcome what the run produced before the failure.

**Independent Test**: a noise run reads `outcome().noise` and gets today's report.

#### P2: The public surface stops leaking the interior (HIM-07)

**User Story**: As a maintainer, I want the items only the library uses to be private, so that `host_surface.tsv` shrinks and an internal change breaks no host.

**Why P2**: Q22.

**Acceptance Criteria**:
1. The system SHALL export `Session::circuit` and `Session::ir` only through the module `piperine::advanced`, documented as unstable.
2. The system SHALL make crate-private `Params`, `Derive`, `Changed`, `ParamPath`, `ParamTarget`, `ParamText`, `LeafInput`, `ParamValue`, `Probe`, `Streams`, `Held`, `Session::context`, `Session::probes` and the per-analysis constructors of `Table`.
3. WHEN `host_surface.tsv` is regenerated THEN the system SHALL hold no row for an item of criterion 2.
4. The system SHALL give a host each column's label through `Table::columns`, the only use a host has of a probe.

**Independent Test**: the `tran_corner` twin and the benches compile against `piperine::advanced`; the surface test passes with the shorter table.

#### P2: A failure's code is a type (HIM-08)

**User Story**: As a host author, I want to match a failure's code without comparing text.

**Why P2**: Q26.

**Acceptance Criteria**:
1. The system SHALL give every code the host can return as a constant of the type `Code`.
2. The system SHALL give `Failure::code` on every variant, `None` where the variant carries none.
3. WHEN a failure carries a code THEN the system SHALL print the report it prints today, byte for byte.
4. The system SHALL hold the list of host codes in one table that the repository guard over spec codes reads.

**Independent Test**: `failure.code() == Some(Code::E0801)` for a misspelt path.

#### P2: One table of request keys (HIM-09)

**User Story**: As a maintainer, I want one data table to state each request key, so that a new key is one row, not four edits.

**Why P2**: Q24 (a); every later merge adds keys.

**Acceptance Criteria**:
1. The system SHALL hold one table `RequestKey` with, per key: name, value kind, the analyses that accept it, whether it has a flag, and whether it has a manifest key.
2. The system SHALL read `[run.<name>]`, build the command line's flags and validate `RequestOverrides` from that table alone.
3. The system SHALL give the Python keywords from that table, exported by the extension.
4. IF a key is given to an analysis its row does not list THEN the system SHALL refuse with `P0010` naming the key and the analysis, as today.
5. WHEN the table is used THEN the system SHALL accept the 37 keys of today with the names, flags and messages they have today.

**Independent Test**: adding a row in a test build makes the key appear in `--help`, in the manifest reader and in Python's keyword list.

#### P2: Determinism is the contract (HIM-10)

**User Story**: As the owner of every result, I want the API to state what a result is a function of.

**Why P2**: Q25 (a); §23.1 rule 12.

**Acceptance Criteria**:
1. The system SHALL state on `Session` that a result is a function of the source, the params, the options and the ordered host actions, the same with or without suspensions, gradients, fusion and any number of threads.
2. WHEN merge 1 lands THEN the system SHALL give every twin, golden and Book listing the bytes it gave before.

**Independent Test**: the seven twins and the Book target pass unchanged apart from renamed identifiers in the listings.

#### P1: The Python mirror of the cut (HIM-11) ⭐ MVP

**User Story**: As a Python host author, I want the same cut, in Python's shape, in the same merge.

**Why P1**: MD-88: no silent omission; the gate is executable.

**Acceptance Criteria**:
1. WHEN merge 1 lands THEN `host_surface.tsv` SHALL hold a `bound` or `exception` row for every public item of the Rust host and no stale row.
2. The system SHALL give Python `Session.set(path, value, at=At.START)` and `Session.drive(port, value, at=At.START)`, and none of `set_at`, `set_text`, `drive_pattern` and `source_at`.
3. The system SHALL give Python `Session.state`, `Session.outcome` and `Session.table`, and none of the per-analysis getters HIM-06 removes.
4. WHEN `Session.run(sink=None)` is given an object with any of `row`, `record` and `progress` THEN the system SHALL call the methods it has, on the calling thread's behalf, in order.
5. The system SHALL give Python `piperine.CompiledDesign` with `Project.build(run, **keys)` and `CompiledDesign.session(**keys)`.
6. WHEN a failure reaches Python THEN its `code` SHALL be the `Code`'s text, as today.
7. WHEN merge 1 lands THEN every new or renamed operation SHALL have a row in `api_cases.tsv` naming the test that runs it.
8. The system SHALL keep the test that pins the absence of `force`, `release`, `wait`, `read` and `run_until` until merge 2 removes it.

**Independent Test**: `pytest crates/piperine-python/tests/test_host_surface.py`.

#### P1: The command line after the cut (HIM-12) ⭐ MVP

**User Story**: As a command-line user, I want nothing to change.

**Why P1**: the cut is an API break, not a behaviour change.

**Acceptance Criteria**:
1. WHEN any of the nine commands runs after merge 1 THEN the system SHALL print the bytes and return the exit code it does today.
2. The system SHALL build the flags of `piperine run` from the table of HIM-09.
3. The system SHALL give the command line no flag for an action, a wait or a sequence.

**Independent Test**: the CLI's output goldens pass unchanged.

#### P2: The documents after the cut (HIM-13)

**User Story**: As a reader, I want the Book's host listings to be the API that exists.

**Why P2**: every listing is held by a test; the cut breaks chapter 1 and the host chapter.

**Acceptance Criteria**:
1. WHEN merge 1 lands THEN every Book listing that names a removed item SHALL be rewritten with the new one and still be held by its test and its `inventory.tsv` row.
2. WHEN merge 1 lands THEN the Book and `GAPS.md` SHALL say nine analyses where they say four.
3. WHEN merge 1 lands THEN `ROADMAP.md` SHALL name `host-improvements` and forward sensitivities.

**Independent Test**: `cargo test -p piperine --test book`.

### Merge 2: the live session

Closes H1 (rest), H6, H19. Origin: `host-iii` HIII-01 to HIII-15, rewritten by the rule of Q2.

#### P1: Run until something happens (HIM-14) ⭐ MVP

**User Story**: As a verification engineer, I want to run a transient until something happens, look, act and continue.

**Why P1**: §23.1 rule 2; Q2: `run_until` is the only control.

**Acceptance Criteria**:
1. WHEN a host calls `run_until` with waits THEN the system SHALL run the transient to the first instant at which a wait fires, suspend there, and return a `Stop` with the instant `(t, n)` and the index of the wait.
2. WHEN `run_until` is called on a `Suspended` session THEN the system SHALL continue the same transient from the suspended instant, with no step repeated and none skipped.
3. WHEN a run is suspended and resumed any number of times with no host action THEN the system SHALL give the same rows and records, byte for byte, as the same run with no wait.
4. WHEN `run_until` is given a stop before the run's stop and no wait fires first THEN the system SHALL suspend at that time and return `StopReason::StopTime`.
5. WHEN several waits fire at the same instant THEN the system SHALL report the first in the order the host gave them.
6. WHEN the run's own stop is reached THEN the system SHALL return `StopReason::RunEnd` and put the session in `Finished`.
7. IF the transient fails during `run_until` THEN the system SHALL return the failure and put the session in `Failed`.
8. WHEN a `finish` record ends the run THEN the system SHALL return `StopReason::Finish` with the record and put the session in `Finished`.
9. WHEN `run_until` is given no wait and no stop THEN the system SHALL run to the run's own stop.
10. IF `run_until` is given a wait and the run's analysis is not a transient THEN the system SHALL refuse with `P0010` naming the analysis.
11. WHEN a wait fires at time 0 THEN the system SHALL suspend at `(0, n)` after the initial values are committed.
12. WHEN the stop given to `run_until` equals a time wait's time THEN the system SHALL report the wait.

**Independent Test**: `ClockGen` suspended at every rising edge prints the same table as the run with no wait.

#### P1: What a host waits on (HIM-15) ⭐ MVP

**User Story**: As a verification engineer, I want to wait on a change, an edge, a value, a record, a time or a crossing.

**Why P1**: `host-iii` Q2 (c); Q3 adds the equality.

**Acceptance Criteria**:
1. WHEN a host waits on `Change(path)` THEN the system SHALL fire at the instant the carrier's value changes.
2. WHEN a host waits on `Rise(path)` or `Fall(path)` of a `Bit<bool>` carrier THEN the system SHALL fire at the instant the value goes from false to true, or from true to false.
3. WHEN a host waits on `Equals(path, value)` THEN the system SHALL fire at the instant the carrier changes to that value, evaluated in the library.
4. WHEN `Equals` names a carrier that already holds the value THEN the system SHALL not fire until the carrier leaves the value and returns to it.
5. WHEN a host waits on `Record(stream)` THEN the system SHALL fire at the instant a record of that stream is emitted and give the record in the `Stop`.
6. WHEN a host waits on `Time(t)` THEN the system SHALL fire at microstep 0 of `t` and make `t` a time point.
7. WHEN a host waits on `Cross` of a probe through a level with a direction THEN the system SHALL locate the crossing within the run's `ttol` as `cross` does, make it a time point, and fire there.
8. IF a wait names a path outside the metadata THEN the system SHALL refuse with `E0801` naming the path, before running.
9. IF `Rise` or `Fall` names a carrier that is not a `Bit<bool>`, or `Equals` gives a value of another type THEN the system SHALL refuse with `E0802` naming the carrier.
10. The system SHALL take no closure and no host code as a wait.

**Independent Test**: the buck host waits on `Equals("mode", "Regulate")` and suspends once, not at every change of `mode`.

#### P1: Read at an instant (HIM-16) ⭐ MVP

**User Story**: As a host author, I want to read any carrier and probe any node while the run is stopped.

**Why P1**: §23.1 rule 2.

**Acceptance Criteria**:
1. WHEN a host reads a carrier or a node of a `Suspended` or `Finished` session THEN the system SHALL give its value at that instant as a `TableCell`.
2. The system SHALL leave the rows, records and later values of a run unchanged by any number of reads.
3. WHEN a host reads a `Ready` session THEN the system SHALL give each carrier's initial value.
4. IF a host reads a node of a `Ready` session THEN the system SHALL refuse with `P0012` naming the node and saying that no operating point was taken.
5. IF a read names a path outside the metadata THEN the system SHALL refuse with `E0801`.

**Independent Test**: suspended at a rising edge of `dv`, the host reads `byte` and finds the value the bench sent.

#### P1: Act only while stopped (HIM-17) ⭐ MVP

**User Story**: As the owner of every result, I want no host code to change the simulation from inside an instant.

**Why P1**: Q2, the user's decision.

**Acceptance Criteria**:
1. WHILE a session is `Suspended` at `(t, n)` the system SHALL apply a `set`, `drive`, `force` or `release` given `At::Now` at `(t, n + 1)`.
2. WHILE a session is `Suspended` the system SHALL apply an action given `At::Time(t2)` with `t2` after `t` as an action scheduled before the run is applied at `t2`.
3. WHILE a session is `Running` the system SHALL give the host no way to call an action: in Rust the sink holds no session, by type.
4. IF a Python sink calls any method of its session during a run THEN the system SHALL raise `HostError` with `P0012` naming the method and the rule.
5. IF a host sets a structural param while `Suspended` THEN the system SHALL refuse with `E0803` naming the param.
6. WHEN a host sets a param of any type while `Suspended` THEN the system SHALL apply it as a host commit due at `(t, n + 1)` and recompute the params derived from it.
7. IF a host calls `subscribe` on a session that is not `Ready` THEN the system SHALL refuse with `E0805`.
8. IF an action is given `At::Start` on a session that is not `Ready` THEN the system SHALL refuse with `E0806`.

**Independent Test**: a `set` at a suspension changes the rows from the next microstep on and none before.

#### P1: Force and release a discrete carrier (HIM-18) ⭐ MVP

**User Story**: As a verification engineer, I want to force a carrier to a value and later release it, so that I inject a fault without editing the model.

**Why P1**: §23.1 rule 3; H19 is a spec divergence today.

**Acceptance Criteria**:
1. WHEN a host forces a discrete carrier THEN the system SHALL give the carrier the forced value from the instant the force applies, whatever its drives write, until it is released.
2. WHEN a forced carrier's value changes at the force or at the release THEN the system SHALL fire `changed()` of that carrier at that instant.
3. WHEN a host releases a forced carrier THEN the system SHALL give it the value its drives resolve to at that instant, the drives having gone on updating underneath.
4. WHEN a host forces a carrier that is already forced THEN the system SHALL replace the forced value.
5. WHEN a host forces or releases a carrier THEN the system SHALL write one record on `log` naming the action, the path, the value and the time.
6. IF a host releases a carrier that is not forced THEN the system SHALL refuse with `P0013` naming the carrier and change nothing.
7. IF a force gives a value whose type is not the carrier's THEN the system SHALL refuse with `E0802`.
8. WHEN a forced carrier is a top `in` port the host also drives THEN the system SHALL show the forced value until the release and the driven value after it.
9. The system SHALL force an `out` port of the top as any other carrier.

**Independent Test**: a counter whose enable is forced low from 1 µs to 2 µs holds its count and counts again after the release; `log` has two records.

#### P1: Force and release a node (HIM-19) ⭐ MVP

**User Story**: As a designer, I want to pin a node to a voltage for a while.

**Why P1**: §23.1's second resolution; Q4 (b).

**Acceptance Criteria**:
1. WHEN a host calls `forceable(node)` on a `Ready` session THEN the system SHALL bind one switchable potential source from that node to `gnd`.
2. WHEN a host forces a forceable node to a voltage THEN the system SHALL hold `v` of the node at that voltage until the release.
3. WHEN a node force is applied or released THEN the system SHALL make that time a time point and treat it as a jump (§15.2).
4. WHEN a node force is released THEN the system SHALL remove the source's branch from the equations from that time on.
5. IF a node force closes a loop of potential contributions THEN the system SHALL fail the run with `E0503` naming the node.
6. IF a host forces a node that was not named forceable THEN the system SHALL refuse with `P0014` naming the node and `forceable`.
7. IF `forceable` is called on a session that is not `Ready` THEN the system SHALL refuse with `P0012`.
8. The system SHALL give a design in which no node is forceable the same matrix and the same rows as before this merge.

**Independent Test**: an RC whose capacitor node is forced to 0 V from 1 ms to 2 ms reads 0 V there and recharges after with the RC time constant.

#### P1: Fusion under the host's reach (HIM-20) ⭐ MVP

**User Story**: As the owner of a large digital design, I want a `force`, a read or a wait on one internal net not to cost the fusion of the whole design.

**Why P1**: AFK-1, AFK-6; V22 refuses a host write to a fused member today.

**Acceptance Criteria**:
1. WHEN a request names paths in `reach` THEN the system SHALL leave on the event engine every instance that owns, defines or commits a named net, with the exclusion `HostReach` naming the path.
2. WHEN a request names paths in `reach` THEN the system SHALL keep fused every other member the fusion plan fuses without them.
3. WHEN a session reports its fusion THEN the system SHALL name each `HostReach` exclusion with its path.
4. IF a host forces, reads or waits on a net that a fused unit keeps private and that `reach` does not name THEN the system SHALL refuse with `P0016` naming the path and `reach`.
5. WHEN a host forces, reads or waits on a top port or on a net no fused unit owns THEN the system SHALL need no entry in `reach`.
6. WHEN a run names nothing in `reach` THEN the system SHALL give the fusion plan and the timing it gives today.
7. WHEN the same run is made with `reach` and with fusion set to `Members` THEN the system SHALL give the same rows and records, byte for byte.
8. The system SHALL give `reach` no manifest key and no flag.

**Independent Test**: a 10 000 flop design with one flop named in `reach` reports one `HostReach` exclusion and forces that flop.

#### P1: Continued transients (HIM-21) ⭐ MVP

**User Story**: As a designer, I want to run a transient to one stop, look, and continue it to a later stop.

**Why P1**: H6; §16.4 rule 1.

**Acceptance Criteria**:
1. WHEN a host calls `continue_to(t2)` on a `Finished` transient THEN the system SHALL extend the run's stop to `t2`, run nothing, and leave the session ready for `run_until`.
2. WHEN a continued transient runs THEN the system SHALL go on from the last instant with its time, event queue, discrete state, instance state and analog history, commit no initial value again, and fire neither `changed()` nor `init()` for the continuation itself.
3. IF `continue_to` is given a stop not after the last instant THEN the system SHALL refuse with `E0806` naming the stop.
4. IF `continue_to` is called on a session that a `finish` record ended THEN the system SHALL refuse with `P0012` naming the record.
5. WHEN a transient is continued from `t1` to `t2` THEN every row and record after `t1` SHALL equal the same run's made in one go with `t1` a time point, exactly for discrete values and records and under `ToleranceContract::TRAN_VOLTAGE` for analog values.
6. WHEN a run with `print_step` is continued THEN the system SHALL append the continuation's rows to the same table, on the same grid, with no row repeated.
7. WHEN a host acts on a `Finished` session before continuing THEN the system SHALL apply the action as a commit collected at the last instant, not as an initial value (§23.1 rule 11).
8. WHILE a continued transient runs `analysis(Static)` SHALL be false.
9. IF `continue_to` is called on a session whose analysis is not a transient THEN the system SHALL refuse with `P0010` naming the analysis.

**Independent Test**: `ClockGen` run to 1 µs then continued to 3 µs prints the same edges as one run to 3 µs.

#### P2: An analysis at a transient's last instant (HIM-22)

**User Story**: As a designer, I want an operating point, a DC sweep, an AC sweep or a noise analysis taken from the state a transient reached.

**Why P2**: H6; §16.4 rule 2.

**Acceptance Criteria**:
1. WHEN a host calls `analyze_here` with `op` on a `Finished` transient THEN the system SHALL solve one more instant at that time, `now()` staying, starting Newton from the transient's final solution, with nothing in the queue coming due.
2. WHEN a host calls `analyze_here` with `dc`, `ac` or `noise` THEN the system SHALL linearize around, or sweep from, that instant's solution and return the table that analysis gives.
3. WHILE an analysis runs at a transient's last instant `analysis(Static)` SHALL be false (G.33).
4. WHEN an analysis at the last instant ends THEN the system SHALL restore the transient's state, so that a continuation after it gives the same rows as one without it (G.34).
5. IF `analyze_here` is called on a session that is not a `Finished` transient THEN the system SHALL refuse with `P0012` naming the state.
6. IF `analyze_here` is given an analysis other than `op`, `dc`, `ac` and `noise` THEN the system SHALL refuse with `P0010` naming the analysis.
7. WHEN `tran_rc` is run to 5 time constants and `ac` runs at its last instant THEN the AC table SHALL agree with ngspice's `.ac` at the same operating point under `ToleranceContract`'s AC constant.

**Independent Test**: a diode driven by a ramp, `ac` at the last instant, equals `ac` around an operating point at the ramp's final value.

#### P1: Cancel a run (HIM-23) ⭐ MVP

**User Story**: As a host author, I want to stop a long transient from another thread and keep what it computed.

**Why P1**: Q10; closes PYH-13.2.

**Acceptance Criteria**:
1. The system SHALL give `CancelToken` as the only object of a run another thread may touch.
2. WHEN a token is cancelled during a transient THEN the system SHALL stop between two accepted steps, never inside an instant or a Newton iteration, return `StopReason::Cancelled`, and put the session in `Suspended`.
3. WHEN `run_until` is called on a session suspended by a cancellation, with a token that is reset THEN the system SHALL give from there the rows the uncancelled run gives.
4. WHEN a token is cancelled during an analysis with no time THEN the system SHALL stop between two points, return `Failure::Cancelled`, and put the session back in `Ready` with nothing changed.
5. WHEN a run carries no token THEN the system SHALL give the bytes and the step count it gives today.

**Independent Test**: a transient cancelled at an arbitrary step and resumed prints the uncancelled table.

#### P2: The buck's first scenario through the host (HIM-24)

**User Story**: As the owner of the buck prototype, I want S1 written as a host test with waits.

**Why P2**: the end-to-end proof of merge 2 on the flagship design (HIII-14).

**Acceptance Criteria**:
1. WHEN a Rust host drives `en` high at 100 µs, waits on `Equals("mode", "Regulate")` and then on `Rise("pgood")` THEN the system SHALL report the two times within the limits of `examples/buck/SPEC.md` §10 S1.
2. WHEN the same sequence is written in Python THEN the system SHALL report the same two times.

**Independent Test**: the buck target named in `examples/buck/README.md`.

#### P1: The Python mirror of the live session (HIM-25) ⭐ MVP

**User Story**: As a Python host author, I want waits, reads, forces and continuations.

**Why P1**: MD-88; PYH-16 deferred exactly this.

**Acceptance Criteria**:
1. The system SHALL give Python `Wait` with the constructors `change`, `rise`, `fall`, `equals`, `record`, `time` and `cross`, and `Stop` with `at`, `reason` and `record`.
2. The system SHALL give Python `Session.run_until`, `read`, `forceable`, `force`, `release`, `continue_to` and `analyze_here`.
3. WHEN a Python host iterates `Session.iterate(waits)` THEN the system SHALL yield one `Stop` per suspension until the run's stop.
4. WHEN `KeyboardInterrupt` arrives during a native call THEN the system SHALL cancel the token, return from the call, and raise `KeyboardInterrupt` with the session `Suspended` and resumable.
5. WHEN merge 2 lands THEN the test that pins the absence of `force`, `release`, `wait`, `read` and `run_until` SHALL be replaced by tests of their presence.
6. WHEN merge 2 lands THEN `host_surface.tsv` SHALL bind `Wait`, `Stop`, `StopReason`, `At`, `HostValue`, `RunSink`, `CancelToken`, `Progress`, `Instant` and `SessionState`, or hold a reviewed exception for each.
7. The system SHALL release the GIL during `run_until` and allow at most one native operation per session at a time.

**Independent Test**: `pytest crates/piperine-python/tests/test_host_actions.py`.

#### P3: The documents of the live session (HIM-26)

**User Story**: As a reader, I want the spec, the Book and `GAPS.md` to describe these calls.

**Why P3**: no behaviour depends on it.

**Acceptance Criteria**:
1. WHEN merge 2 lands THEN the amendments S-1 to S-4 SHALL be in `docs/spec/`, approved by the user.
2. WHEN merge 2 lands THEN `GAPS.md` SHALL no longer list H6, H19, nor the `force`, wait and read parts of H1, and SHALL list V22 as narrowed to unnamed paths.
3. WHEN merge 2 lands THEN the Book SHALL show one Rust and one Python host that wait, read and force, each a listing held by a test.

**Independent Test**: `cargo test -p piperine --test book`.

### Merge 3: analyses

Closes H2 (S-parameters, Fourier, distortion), H3 (`ttol`), H4 (operating-point variables), H14, H16, H17, V6. Origin: `host-analyses` HAN-01 to HAN-12.

#### P1: S-parameters (HIM-27) ⭐ MVP

**User Story**: As an RF or interconnect designer, I want the S-matrix between named ports.

**Why P1**: H2; the solver already computes it.

**Acceptance Criteria**:
1. WHEN a run gives `analysis = "sp"`, `ports` and the frequency keys of `ac` THEN the system SHALL give a table with `freq` and, for each pair `(i, j)` of ports in order, `mag(S<i><j>)` and `phase(S<i><j>)`, one row per frequency.
2. WHEN `z0` is one number THEN the system SHALL use it for every port.
3. WHEN `z0` is a list THEN the system SHALL use its k-th entry for the k-th port.
4. IF an `sp` run lacks `ports`, gives it empty, or names one node twice THEN the system SHALL refuse with `P0010` naming the key.
5. IF a `ports` entry names no node THEN the system SHALL refuse with `E0801` naming it.
6. IF `z0` is not greater than 0, or is a list whose length differs from `ports` THEN the system SHALL refuse with `P0010` naming the key.
7. IF a `ports` entry names a node pair THEN the system SHALL refuse with `P0010` saying that a port is a node to `gnd`.
8. IF the port-terminated matrix is singular at a frequency THEN the system SHALL fail the run with the solver's error naming the frequency.
9. WHEN the twin `sp_lpf` runs `sp` THEN each `S<i><j>` SHALL agree with ngspice's `.sp` under the S-parameter constant of `ToleranceContract`.
10. WHEN merge 3 lands THEN the module documentation of `sp.rs` SHALL describe ports given by the run (closes V6).

**Independent Test**: `piperine run sp_lpf.msl --analysis sp --ports in,out --z0 50 --from 1e3 --to 1e9 --per-decade 10`.

#### P1: Fourier (HIM-28) ⭐ MVP

**User Story**: As a designer, I want the harmonics of a signal over its last period, as ngspice's `.four` gives them.

**Why P1**: H2.

**Acceptance Criteria**:
1. WHEN a `transient` run gives `fourier = f` THEN the system SHALL put in the outcome one Fourier table per printed analog signal, with the rows 0 to `harmonics`, each with frequency, magnitude, phase, normalized magnitude and normalized phase, and a `thd` in percent.
2. WHEN a `pss` run gives `fourier = f` THEN the system SHALL compute the tables over the converged period.
3. IF `fourier` is not greater than 0, or `harmonics` is not an integer of at least 1 THEN the system SHALL refuse with `P0010` naming the key.
4. IF the run is shorter than one period `1/f` THEN the system SHALL refuse with `P0010` naming `fourier` and `stop`.
5. IF `fourier` is given to an analysis other than `transient` and `pss` THEN the system SHALL refuse with `P0010` naming the key and the analysis.
6. WHEN a printed signal is a discrete carrier THEN the system SHALL compute no Fourier table for it.
7. The system SHALL give the same computation as `Fourier::of` over a table, a signal and a request.
8. WHEN the fundamental's magnitude is 0 THEN the system SHALL give an absent cell for the normalized magnitude, `hd2`, `hd3` and `thd`, never a division by zero.
9. WHEN the twin `four_clip` runs a transient with `fourier` THEN each harmonic's magnitude and the THD SHALL agree with ngspice's `.four` under the Fourier constant of `ToleranceContract`.

**Independent Test**: `piperine run four_clip.msl --analysis transient --stop 5e-3 --fourier 1e3`.

#### P1: Distortion from the steady state (HIM-29) ⭐ MVP

**User Story**: As an analog designer, I want HD2, HD3 and THD of a stage at steady state.

**Why P1**: H2; `host-analyses` Q2 (b).

**Acceptance Criteria**:
1. WHEN a `pss` or `transient` run gives `fourier` THEN each Fourier table SHALL give `hd2` and `hd3`, the magnitudes of harmonics 2 and 3 over harmonic 1, in percent.
2. WHEN a bench drives two tones whose frequencies are integer multiples of `fourier` THEN the table SHALL give the intermodulation products at the harmonic rows they fall on.
3. IF a run gives `analysis = "disto"` THEN the system SHALL refuse with `P0010` saying that distortion is the `fourier` key on a `pss` run.

**Independent Test**: a diode-loaded amplifier with a 1 kHz sine, `pss` with `fourier = 1e3`, gives `hd2` within the contract of ngspice's `.four`.

#### P2: Operating-point variables (HIM-30)

**User Story**: As a device author, I want to read the named `let`s of my `analog` block after an analysis.

**Why P2**: H4; §21 rule 6.

**Acceptance Criteria**:
1. WHEN `print` names `<instance>.<name>` of a named `let` of `analog` THEN the system SHALL print its value at the solution: once for `op`, per point for `dc`, at the operating point for `ac` and `sp`, per row for a transient.
2. WHEN a branch did not assign the `let` in a solution THEN the system SHALL give an absent cell for that row.
3. WHEN a host asks for metadata THEN the system SHALL list every operating-point variable with its path and type, in instance order.
4. IF `print` names a `let` of a reaction or a function THEN the system SHALL refuse with `E0801` saying that only a named `let` of `analog` is an operating-point variable.
5. WHERE the interpreter backend exists and a run on it prints an operating-point variable the system SHALL refuse with `P0010` naming `--backend rust`.
6. WHEN the twin `dio_op` prints the diode's current `let` THEN its value SHALL agree with ngspice's `@d1[id]` under `ToleranceContract::DC_CURRENT`.

**Independent Test**: `piperine run dio_op.msl --analysis op --print d1.id`.

#### P2: The small gaps this group owns (HIM-31)

**User Story**: As a designer, I want the four small host gaps closed with the analyses.

**Why P2**: each has `host-analyses` as its owner in `GAPS.md`, or no owner (H3).

**Acceptance Criteria**:
1. WHEN `print` names `i(<instance>)` of an instance with no potential branch in a `transient`, `ac`, `pss` or `sens` run THEN the system SHALL print the flow (closes H14).
2. WHEN a run gives `dt_min` THEN the system SHALL use it as the transient's minimum step (closes H16).
3. WHEN a run gives `ttol` THEN the system SHALL use it as the default `ttol` of every `cross` that names none (closes H3).
4. WHEN `--stream` names a stream whose name is also a signal's THEN the system SHALL decode the records with the stream's layout (closes H17).
5. WHEN `tran_corner` runs with `dt_min = 1e-9` from the command line THEN the system SHALL give the rows it gives through `piperine::advanced` today.

**Independent Test**: `piperine run tran_corner.msl --analysis transient --dt-min 1e-9`.

#### P1: The shells of the analyses (HIM-32) ⭐ MVP

**User Story**: As a command-line and Python user, I want every analysis of merge 3 from a key, a flag and a keyword.

**Why P1**: MD-65, MD-88.

**Acceptance Criteria**:
1. The system SHALL give the keys `ports`, `z0`, `fourier`, `harmonics`, `dt_min` and `ttol` a row of the key table, a flag and a Python keyword.
2. WHEN an `sp` run completes on the command line THEN the system SHALL print and write CSV as an `ac` run does, the analysis named `sp`.
3. WHEN a run with `fourier` completes on the command line THEN the system SHALL print each Fourier table after the run's own.
4. WHEN `piperine info` runs THEN the system SHALL print a table `opvars`.
5. The system SHALL give Python `outcome.fourier`, `piperine.Fourier.of` and `Metadata.operating_point_variables`.
6. WHEN merge 3 lands THEN the Book SHALL show one `sp` run, one `fourier` run and one operating-point variable, each held by a test, and `GAPS.md` SHALL drop the rows this merge closes.

**Independent Test**: `pytest crates/piperine-python/tests/test_analyses.py`.

### Merge 4: batches

Closes H2 (several sweep axes), H7, L61. Origin: `sweeps-montecarlo-optimization` SMO-01 to SMO-16.

#### P1: Sweeps over several axes (HIM-33) ⭐ MVP

**User Story**: As a designer, I want a run repeated over a grid of params, in one table.

**Why P1**: H2.

**Acceptance Criteria**:
1. WHEN `Sweep::run` is given axes THEN the system SHALL run the analysis at every point of their product, outermost axis first, and give one table with one leading column per axis, named by the param's path.
2. WHEN a `dc` run is swept THEN the system SHALL make the `dc` sweep the innermost axis.
3. WHEN an axis gives values THEN the system SHALL take them in the order given.
4. WHEN an axis is logarithmic THEN the system SHALL take `points` values evenly spaced in the logarithm from `from` to `to`, both included.
5. The system SHALL change a non-structural param between points by a `set` on a session of the one `CompiledDesign`, with no elaboration and no `rustc`.
6. IF an axis names no param THEN the system SHALL refuse with `E0801` naming it.
7. IF an axis has no point, a step that does not move toward `to`, or a logarithmic bound not greater than 0 THEN the system SHALL refuse with `P0010` naming the axis.
8. WHEN a point's values fail a param's `where` THEN the system SHALL not simulate the point and SHALL hand the `BatchSink` that point with the `E0802` failure.

**Independent Test**: `ac_rc` swept over `r1.r = 1e3, 2e3, 4e3` gives three families whose corners agree with three single runs.

#### P1: A structural param in a batch (HIM-34) ⭐ MVP

**User Story**: As a designer, I want to sweep the number of sections of a ladder.

**Why P1**: Q15 (b); closes L61.

**Acceptance Criteria**:
1. WHEN a batch varies a structural param THEN the system SHALL build one `CompiledDesign` per distinct structure, reuse it for every point that has it, and `set` the other params.
2. WHEN two points share a structure THEN the system SHALL invoke the compiler at most once for both.
3. WHEN merge 4 lands THEN MD-18 SHALL say that a value change never recompiles and a structure compiles once.

**Independent Test**: a ladder swept over `n = 2, 4, 2` builds twice.

#### P1: Monte Carlo (HIM-35) ⭐ MVP

**User Story**: As a designer, I want to draw param values from distributions and see each draw's targets, requires and the yield.

**Why P1**: H7; §23.1 rule 5.

**Acceptance Criteria**:
1. WHEN `MonteCarlo::run` is given `draws = N`, a seed and `vary` THEN the system SHALL run the analysis `N` times, each with the varied params drawn from their distributions.
2. WHEN a `vary` entry is normal with a relative spread `r` THEN the system SHALL draw from a normal distribution with the param's value as mean and `r` times its magnitude as standard deviation.
3. WHEN a `vary` entry is uniform with `lo` and `hi` THEN the system SHALL draw uniformly in `[lo, hi]`.
4. WHEN a `vary` entry names `<Module>::<param>` with the scope `Global` THEN the system SHALL give every instance of that module the same drawn value in a draw.
5. WHEN a `vary` entry names `<Module>::<param>` with the scope `Instance` THEN the system SHALL give each instance its own draw.
6. IF a `vary` entry names no param THEN the system SHALL refuse with `E0801` naming it.
7. IF `draws` is less than 1, a spread is negative, or `lo` is greater than `hi` THEN the system SHALL refuse with `P0010` naming the key.
8. WHEN two runs give the same source, params, seed and `draws` THEN the system SHALL give the same drawn values and the same results, bit for bit, whatever the number of jobs.
9. WHEN the draws run on several threads THEN the system SHALL give the outcomes in draw order.
10. WHEN a Monte Carlo run completes THEN each draw's outcome SHALL give the draw index, every drawn value, each `target`'s last margin and each `require`'s verdict, `Pass` or `Fail`.
11. WHEN a Monte Carlo run completes THEN the system SHALL give the yield: the share of draws in which every `require` passed and every constraint target is at or above zero.
12. WHEN `sweeps` and `mc` are both given THEN the system SHALL run the Monte Carlo at every sweep point, the sweep outermost.
13. WHEN a `vary` entry and `params` name the same param THEN the system SHALL draw around the value `params` gives.

**Independent Test**: a divider with two 1 % resistors, 1000 draws, gives an output standard deviation within 5 % of the closed form.

#### P1: A point's failure is a value (HIM-36) ⭐ MVP

**User Story**: As a designer, I want one failed draw not to cost me the other 999.

**Why P1**: Q16 (b), Q10 (batch).

**Acceptance Criteria**:
1. IF one point's analysis fails THEN the system SHALL keep that point's failure as its outcome and run the other points.
2. WHEN a draw fails a param's `where`, a box bound included THEN the system SHALL not simulate it, SHALL not clip it, and SHALL count it as failed with the `E0802` failure.
3. WHEN a point completes THEN the system SHALL call `BatchSink::point` with its index, values and outcome.
4. IF a batch's token is cancelled THEN the system SHALL return `Failure::Cancelled`, every point that finished having been handed to the `BatchSink`.
5. IF a batch's request is malformed THEN the system SHALL refuse before simulating any point.

**Independent Test**: a Monte Carlo in which one draw makes the circuit singular reports 999 outcomes and one failure.

#### P1: Optimization (HIM-37) ⭐ MVP

**User Story**: As a designer, I want the host to vary my params inside their `where` bounds to maximize my targets while keeping my constraints.

**Why P1**: H7; §23.2.

**Acceptance Criteria**:
1. WHEN `Optimize::run` is given `vary`, `objectives` and `constraints` THEN the system SHALL search values of the varied params that maximize the combined objectives while every constraint target's last margin is at or above zero and every `require` passes.
2. The system SHALL combine several objectives as the smallest objective margin, and as their sum where `combine` is `Sum`.
3. The system SHALL read each varied param's bounds from its `where`, and SHALL give no bound to a param whose `where` gives none.
4. WHEN a varied param's `where` is not a box THEN the system SHALL evaluate it before each candidate and never simulate a candidate that fails it.
5. WHEN the optimization ends THEN the system SHALL give the best feasible values, each objective's and constraint's margin there, the number of candidates simulated and the reason it stopped.
6. IF a name of `objectives` or `constraints` is not a `target` the run emits THEN the system SHALL refuse with `E0801` naming it.
7. IF no candidate tried is feasible THEN the system SHALL fail with `P0015` naming the constraint with the most negative margin at the best candidate.
8. WHEN a candidate is simulated THEN the system SHALL call `BatchSink::point` with its values and margins.
9. IF `method` is `Gradient` before merge 5 THEN the system SHALL refuse with `P0001` naming the method and its owner.
10. IF `optimize` and `mc` are given without the yield objective THEN the system SHALL refuse with `P0010` naming the two keys.
11. WHEN the RC sizing twin maximizes `bw_margin` under `area_margin` THEN the system SHALL reach the closed-form optimum within 1 %.

**Independent Test**: `piperine run size_rc` prints the closed-form `r` and `c` within 1 %.

#### P3: Yield optimization (HIM-38)

**User Story**: As a designer, I want to center a design on its Monte Carlo yield.

**Why P3**: the last row of §23.2's table; it composes HIM-35 and HIM-37.

**Acceptance Criteria**:
1. WHEN `Optimize` is given the yield objective and a `MonteCarlo` THEN the system SHALL maximize the yield of HIM-35 over the varied params, with the same seed at every candidate.

**Independent Test**: a comparator with an offset window centers its threshold param in the window.

#### P1: The shells of the batches (HIM-39) ⭐ MVP

**User Story**: As a command-line and Python user, I want batches from a run a project keeps.

**Why P1**: Q14 (b); MD-65: the key is the shell of the library type.

**Acceptance Criteria**:
1. The system SHALL give `[run.<name>]` the keys `sweeps`, `mc`, `vary` and `optimize`, each filling the library type and nothing else.
2. The system SHALL give the flags `--sweeps <path>=<from>:<to>:<step>`, `--sweeps <path>=<v1>,<v2>,..`, `--mc draws=<n>,seed=<s>` and `--vary <path>=<dist>,<key>=<value>`, a flag list replacing the key.
3. The system SHALL give `optimize` no flag.
4. WHEN `piperine run` runs a batch THEN the system SHALL print one line per point as it completes, then the table or the report.
5. WHEN `piperine test` runs a Monte Carlo run THEN the system SHALL fail it when any draw has a failing `require`, and print the yield, targets only reporting.
6. The system SHALL give Python `Project.sweep`, `Project.monte_carlo` and `Project.optimize`, with `Axis`, `normal`, `uniform`, `MonteCarloReport`, `DrawOutcome` and `OptimizeReport`.
7. WHEN a Python batch is interrupted THEN the system SHALL raise `KeyboardInterrupt` with the finished points available.
8. WHEN merge 4 lands THEN the Book SHALL show a two-axis sweep, a Monte Carlo run and an optimization, each held by a test, and `GAPS.md` SHALL drop H7, L61 and the sweep-axis part of H2.

**Independent Test**: `piperine test yield` on the divider package.

#### P1: Batches on several threads (HIM-40) ⭐ MVP

**User Story**: As a designer, I want 1000 draws to use my cores.

**Why P1**: Q12 (a).

**Acceptance Criteria**:
1. WHEN a batch is given `jobs = k` THEN the system SHALL run at most `k` points at a time, each on a session of its own, created on the thread that runs it.
2. WHEN `jobs` is absent THEN the system SHALL run one point at a time.
3. The system SHALL share one `CompiledDesign` per structure between the threads of a batch.
4. WHEN a batch runs with any `jobs` THEN the system SHALL call `BatchSink::point` in index order.

**Independent Test**: the divider's 1000 draws give the same report bytes with `jobs` 1 and 8.

### Merge 5: gradients

Closes H8; raises `E0807` to `E0809`. Origin: `gradients` GRD-01 to GRD-14, with Q18 (c) and Q19.

#### P1: Which params have a gradient (HIM-41) ⭐ MVP

**User Story**: As a host author, I want to know which params have a gradient and why the others do not.

**Why P1**: §21 rules 7 and 10; §23.3 rule 6.

**Acceptance Criteria**:
1. The system SHALL mark as a gradient param every `f64` param that reaches a contribution, a probe-reading expression or an event time, an `after` delay included.
2. The system SHALL mark as having no gradient every param that only selects or only feeds discrete values that are not real.
3. WHEN a host asks for metadata THEN each param SHALL carry its gradient availability and, when it has none, the reason: selects, discrete only, structural, not a float, or excluded.
4. WHEN a run gives `exclude_gradients` THEN the system SHALL treat those params as having no gradient for that session.
5. IF an `exclude_gradients` entry names no param THEN the system SHALL refuse with `E0801` naming it.

**Independent Test**: `piperine info` on a module with a selecting param and a resistance lists one gradient param and one reason.

#### P1: Gradients at an operating point (HIM-42) ⭐ MVP

**User Story**: As a designer, I want `∂(record)/∂p` and `∂v/∂p` at an operating point.

**Why P1**: the cheap case; the solver holds the machinery.

**Acceptance Criteria**:
1. WHEN an `op` or `dc` run gives `gradients` THEN the system SHALL give, per printed signal and per real field of every record emitted there, its derivative with respect to each named param, at each sweep point.
2. The system SHALL give at an operating point the value the forward sensitivity gives, whatever method computes it.
3. WHEN a record's field is an expression of probes and params THEN its derivative SHALL be the chain rule through that expression.
4. WHEN the twin `sens_divider` runs `op` with `gradients` of both resistances THEN each derivative SHALL agree with ngspice's `.sens` under the sensitivity constant of `ToleranceContract`.

**Independent Test**: a divider's record `ratio` differentiated with respect to `r1.r` equals `-r2 / (r1 + r2)^2`.

#### P1: Gradients along a transient (HIM-43) ⭐ MVP

**User Story**: As a designer of a switching circuit, I want the derivative of a record emitted during a transient, across the events of the run.

**Why P1**: H8's core; §23.3 rules 1 to 4.

**Acceptance Criteria**:
1. WHEN a `transient` run gives `gradients` THEN the system SHALL integrate the forward sensitivity of every analog unknown with respect to each named param, with the run's own steps and integration method.
2. WHEN a record depends on no event THEN the system SHALL give its gradient from the forward sensitivities alone.
3. WHEN a record depends on an event THEN the system SHALL give the gradient §23.3 rules 2 to 4 define, within `ToleranceContract::GRADIENT`.
4. The system SHALL give a `Logic` or an `Option` carrier no sensitivity (§23.3 rule 4g).
5. IF a record has an absent real field THEN the system SHALL give an absent gradient, never 0.
6. WHEN the twin `cmp_edge` runs THEN the edge time's derivative with respect to `vth` SHALL equal `1 / v'(inp)(t*)` within `ToleranceContract::GRADIENT`.
7. WHEN an RC charges until a `cross` samples a `Bit<f64>` THEN the sample's gradient with respect to `r` SHALL equal the closed form within `ToleranceContract::GRADIENT`.
8. WHEN a buck with its closed loop runs 50 µs with `gradients` of the output capacitance THEN the gradient of a record of the output voltage at 50 µs SHALL agree with the central finite difference of whole runs under `ToleranceContract::GRADIENT`.

**Independent Test**: the `cmp_edge` twin.

#### P1: No gradient, named (HIM-44) ⭐ MVP

**User Story**: As a host author, I want a diagnostic naming the event when a gradient does not exist, so that I never optimize on a wrong number.

**Why P1**: §23.3 rule 5; `E0807` to `E0809` are specified and never raised.

**Acceptance Criteria**:
1. IF a `cross` a record depends on is grazing at `t*` THEN the system SHALL give `E0807` naming the `cross` instance and `t*` in place of that record's gradient.
2. IF an event a record depends on appears or disappears when the param moves THEN the system SHALL give `E0808` naming the event in place of that record's gradient.
3. IF a gradient is requested with respect to a param that has none, or that the session excludes THEN the system SHALL refuse at `open` with `E0809` naming the param and the reason.
4. WHEN some records depend on a named event and others do not THEN the system SHALL give numbers for the others.
5. The system SHALL give `E0807` and `E0808` as values of the gradient entry, never as a failure of the run.

**Independent Test**: a ramp that just touches a threshold gives `E0807`; a param feeding only a `match` gives `E0809`.

#### P1: The trajectory does not move (HIM-45) ⭐ MVP

**User Story**: As the owner of every result, I want gradients to be read-only.

**Why P1**: §23.3's dynamic semantics.

**Acceptance Criteria**:
1. The system SHALL give, with `gradients` and without, the same accepted times, values, event times and records, bit for bit.
2. WHEN a run names no gradient THEN the system SHALL compute nothing for gradients.

**Independent Test**: the buck's 50 µs run with and without `gradients` prints the same bytes.

#### P2: Reading gradients (HIM-46)

**User Story**: As a host author, I want gradients from the library, from a run key and from Python.

**Why P2**: `gradients` Q3 (c).

**Acceptance Criteria**:
1. WHEN a session has run with `gradients` THEN the outcome SHALL give, per record, per real field and per param, the derivative or the diagnostic that replaces it.
2. WHEN a transient with `gradients` prints signals THEN the system SHALL add the columns `d(<signal>)/d(<param>)` on the run's rows.
3. The system SHALL give `gradients` and `exclude_gradients` a row of the key table, a flag and a Python keyword.
4. WHEN a run with `gradients` completes on the command line THEN the system SHALL print, after the table, one table with the columns `record`, `field`, `param` and `value`, a diagnostic printed in place of `value`.
5. WHEN `piperine info` runs THEN its `params` table SHALL have a column `gradient`.
6. WHERE the interpreter backend exists and `gradients` is given on it the system SHALL refuse with `P0010` naming `--backend rust`.
7. The system SHALL give Python `outcome.gradients`, each entry's `value` a `float` or a `piperine.NoGradient` carrying the code.
8. WHEN merge 5 lands THEN the Book SHALL show one gradient run of the `Comparator` of §23.3, held by a test, and `GAPS.md` SHALL drop H8 and the three codes from its list of codes no source raises.

**Independent Test**: `piperine run cmp_edge --gradients cmp.vth` prints the edge record's derivative.

#### P2: Optimization by gradients (HIM-47)

**User Story**: As a designer, I want the optimizer to use the model's own derivatives.

**Why P2**: `sweeps-montecarlo-optimization` Q4 (c).

**Acceptance Criteria**:
1. WHEN `Optimize` is given `method = Gradient` THEN the system SHALL search with the gradients of the objectives and constraints.
2. IF a varied param has no gradient while the method is `Gradient` THEN the system SHALL refuse with `E0809` naming it.
3. IF a candidate's gradient is replaced by `E0807` or `E0808` THEN the system SHALL take that step without the gradient and report the event in the candidate's outcome.

**Independent Test**: the RC sizing twin reaches the same optimum with fewer candidates than Nelder-Mead.

### Merge 6: live param defaults

No folder existed; this is the spec. Relaxes `E0803`; option 2 of the 2026-11-24 structural-param decision; Q20 (a).

#### P1: A default follows the param it reads (HIM-48) ⭐ MVP

**User Story**: As a designer, I want `bw: f64 = f / gain` to move when the host sets `gain`.

**Why P1**: F2: today that `set` is refused with `E0803` because the default folds `gain` into the body.

**Acceptance Criteria**:
1. The system SHALL not make a param structural for the sole reason that another param's default reads it.
2. WHEN a host sets a param that a tracking default reads THEN the system SHALL recompute that default, and every param derived from it, by the functions of the `DerivePlan`.
3. WHEN a recomputed default fails its param's `where` THEN the system SHALL refuse the `set` with `E0802` naming both params and undo every change of that `set`.
4. IF a param is structural for another reason THEN the system SHALL still refuse its `set` after `open` with `E0803`.
5. WHEN a default reads a structural param THEN the system SHALL fold it at elaboration, as today.
6. WHEN no host sets anything THEN the system SHALL give every design the values, the bodies and the bytes it gives today.
7. WHEN a default is recomputed during a run THEN the system SHALL apply it as a host commit due with the `set` that caused it.

**Independent Test**: `set("amp.gain", 10.0)` changes `amp.bw` in the metadata and in the next rows.

#### P1: Pin and unset (HIM-49) ⭐ MVP

**User Story**: As a host author, I want an explicit value to win over the default until I give the default back.

**Why P1**: Q20 (a).

**Acceptance Criteria**:
1. WHEN a host sets a param that has a tracking default THEN the system SHALL pin it: later sets of the params it reads leave it unchanged.
2. WHEN a host calls `unset` on a pinned param THEN the system SHALL recompute its default from the current values and make it tracking again.
3. WHEN a host asks for metadata THEN each param SHALL say whether it is `Literal`, `Tracking` with the params it reads, or `Pinned`.
4. WHEN `unset` is called on a param that is tracking or literal THEN the system SHALL change nothing and return success.
5. IF `unset` names a param with no default THEN the system SHALL refuse with `E0802` saying that the param has no default.
6. WHEN a placement or the request gives a param a value THEN the system SHALL open the session with that param pinned.

**Independent Test**: set `gain`, set `bw`, set `gain` again: `bw` stays; `unset("amp.bw")`: `bw` follows.

#### P2: The shells of live defaults (HIM-50)

**User Story**: As a command-line and Python user, I want to see which params track.

**Why P2**: MD-88; MD-65.

**Acceptance Criteria**:
1. The system SHALL give Python `Session.unset(path, at=At.NOW)` and `ParamInfo.binding`.
2. WHEN `piperine info` runs THEN its `params` table SHALL have a column `binding`.
3. WHEN a batch varies a param a tracking default reads THEN the system SHALL recompute the default at every point with no recompilation.
4. WHEN merge 6 lands THEN the amendment S-8 SHALL be in `docs/spec/`, approved by the user, and `GAPS.md` L61 SHALL no longer list "a reached param".

**Independent Test**: `piperine info amp.msl` prints `tracking(gain, f)` for `bw`.

### Merge 7: Python async

#### P3: `await` on a run (HIM-51)

**User Story**: As a Python host author, I want to `await` a wait, as the sketch of §23.1 shows.

**Why P3**: Q13: later, in a layer over the pull; this feature owns it (AFK-8).

**Acceptance Criteria**:
1. WHEN a coroutine awaits `Session.run_until_async(waits)` THEN the system SHALL run the native call off the event loop and resume the coroutine with the `Stop`.
2. The system SHALL write the async layer in pure Python over `run_until`, with no native change.
3. WHEN the awaiting task is cancelled THEN the system SHALL cancel the run's token and leave the session `Suspended` and resumable.
4. The system SHALL hold the async members as `host_surface.tsv` rows of kind `python-layer`, each naming the synchronous member it wraps.
5. WHEN the UART sketch of §23.1 is written with the async layer THEN the system SHALL pass it as a test.

**Independent Test**: `pytest crates/piperine-python/tests/test_async.py`.

---

## Edge Cases

- WHEN a `Sweep` has one axis with one value THEN the system SHALL give the table of the single run with one leading column.
- WHEN a Fourier signal is constant THEN the system SHALL give a THD of 0 and every normalized phase of 0.
- IF `continue_to` is called while a force is active THEN the system SHALL keep the force across the continuation.
- IF a session is dropped while `Suspended` THEN the system SHALL release the circuit before the library, with no error.
- WHEN a `CancelToken` is cancelled before `run_until` is called THEN the system SHALL return `StopReason::Cancelled` at the current instant with no step taken.
- IF a host forces a path that is a param THEN the system SHALL refuse with `E0804` saying that a param is set, not forced.
- WHEN a delayed commit `q <- x after d` carries a real value in a run with gradients THEN the system SHALL move its due time by `dt*/dp + ∂d/∂p` (§23.3 rule 4d).
- WHEN a settle commit is made at a time point chosen by step control in a run with gradients THEN the system SHALL give it a `dt*/dp` of 0 (§23.3 rule 4e).
- IF two tracking defaults read each other through `unset` and `set` in one call THEN the system SHALL recompute in declaration order, each default reading only params declared before it (§8.1.16).

---

## Decision coverage

Every question of the document's section D, and where this spec reflects it.

| Q | Decision | Reflected in |
| - | -------- | ------------ |
| Q1 | Runtime state enum | HIM-03 |
| Q2 | Pull controls, push observes | HIM-05 AC 3, HIM-14, HIM-17 |
| Q3 | `Wait::Equals` | HIM-15 AC 3 and 4 |
| Q4 | Nodes named by `forceable` before the run | HIM-19; AFK-6 for fused-private paths (HIM-20) |
| Q5 | Four verbs with `HostValue` and `At`; the seven removed | HIM-04; `force` and `release` in HIM-18 |
| Q6 | `&mut dyn RunSink` per call | HIM-05 AC 1 |
| Q7 | `CompiledDesign` | HIM-02 |
| Q8 | `RunOutcome` | HIM-06; extended by HIM-28, HIM-46 |
| Q9 | Rows through `RunSink::row` | HIM-05 AC 4 and 9 |
| Q10 | `CancelToken`; resumable in a session, `Failure::Cancelled` in a batch | HIM-23, HIM-36 AC 4; AFK-7 |
| Q11 | Progress through the same sink | HIM-05 AC 6, HIM-36 AC 3 |
| Q12 | `CompiledDesign: Send + Sync`, `Session: Send`, `jobs` | HIM-02 AC 4, HIM-05 AC 8, HIM-40; F1 |
| Q13 | Python async later, over the pull, owned here | HIM-51; AFK-8 |
| Q14 | Library, keys and flags | HIM-39 |
| Q15 | One compile per distinct structure | HIM-34 |
| Q16 | A point's failure is a value | HIM-36 |
| Q17 | Worst margin, `Sum` optional | HIM-37 AC 2 |
| Q18 | No ABI change now; lanes as ABI 1.1 later | HIM-43; Out of Scope; design.md "Gradients" |
| Q19 | Forward sensitivities; fix the ROADMAP | HIM-42 AC 2, HIM-43 AC 1, HIM-13 AC 3; AFK-3 |
| Q20 | A default tracks until pinned; `unset` gives it back | HIM-48, HIM-49 |
| Q21 | No `Api` prefix | HIM-01 |
| Q22 | `piperine::advanced` for `circuit` and `ir`; the rest private | HIM-07 |
| Q23 | No sequencing on the command line | HIM-12 AC 3, HIM-20 AC 8; Out of Scope |
| Q24 | One `RequestKey` table | HIM-09; AFK-4 |
| Q25 | Determinism as contract, extensions included | HIM-10, HIM-14 AC 3, HIM-20 AC 7, HIM-35 AC 8, HIM-45 |
| Q26 | `Code` type and `Failure::code` | HIM-08 |

The B9 to-fix list: "V1 position 10" is gone with the old specs; the `host-ii`, `solver-hygiene` and `msl-fixes` dependencies are met (F3); noise is unconditional (HIM-22 AC 2); `Equals` (HIM-15); Python async has an owner (HIM-51); fusion (HIM-20); Q18 (c) (HIM-43); HIII-05 to HIII-09 rewritten (HIM-14 to HIM-17); `host_surface.tsv` (HIM-11, HIM-25); Book chapters (HIM-13); `known_or` (HIM-43 AC 4); ROADMAP (HIM-13 AC 3); `CompiledDesign` for batches (HIM-33 AC 5, HIM-40); Book tests in `tests/book/` (every Independent Test names that target); `live-param-defaults` has a spec (HIM-48 to HIM-50); "four analyses" (HIM-13 AC 2).

## Amendments needed

To do in the merge named. Nothing under `docs/` is edited by this spec. A change to `docs/spec/` is the user's to approve.

### `docs/spec/`

| # | Where | Amendment | Merge |
| - | ----- | --------- | ----- |
| S-1 | Part VIII §23.1, after rule 4 | A host action that changes the simulation is taken while the run is stopped; what the host receives during a run is read-only. A run is advanced only by the host's request (Q2) | 2 |
| S-2 | Part VIII §23.1 rule 2 | What a host waits on: a carrier's change, an edge, an equality, a record, a time, a host-armed crossing. "Any event of the model" becomes these; the model's own reactions wait for a naming rule | 2 |
| S-3 | Part VIII §23.1, second resolution | A node is forced only if the host named it before the run | 2 |
| S-4 | Part V §16.4; Appendix G rows G.33, G.34, G.35 | G.33: `analysis(Static)` is false. G.34: no commit of the analysis survives; the transient's state is restored. G.35: no continuation after `finish` | 2 |
| S-5 | Part VIII §23 options table; Part V §16.3 | The default `ttol` as a run option; `sp` and Fourier named as host analyses; distortion is the Fourier of the steady state | 3 |
| S-6 | Part VIII §23.1 rule 5 and rule 7; §23.2 rule 6 | Monte Carlo sets non-structural params on the compiled design; a structural value elaborates once per distinct structure. Several objectives combine as the worst margin. A point's failure does not end a loop | 4 |
| S-7 | Part VIII §23.2 table and §23.3 rule 1 | "the solver's adjoint sensitivity" and "forward or adjoint" become forward sensitivities (Q19); a method that gives the identical value at an operating point is allowed | 5 |
| S-8 | Part II §8.1.2 and §8.1.16; Part VIII §23.1 rule 7 | A default that reads a param is live: it tracks until a `set` pins it, and `unset` gives it back. A param is not structural because a default reads it. `E0803`'s condition narrows | 6 |
| S-9 | Part VIII §23.1 errors table | Optional, the user's call: promote `P0012` to `P0016` to `E08xx` codes | 2 |
| S-10 | Part VIII §23.1 Python sketch | Mark the synchronous API as the contract and the `await` form as a layer over it; rename the sketch's calls to the delivered ones | 7 |

### The Book

| # | Where | Amendment | Merge |
| - | ----- | --------- | ----- |
| B-1 | Chapter 1, "Run it from a program" (Rust and Python) | `Project`, `Verdict`, `&mut verdict`; no `Rc<RefCell<..>>` | 1 |
| B-2 | The host chapter (23) | Every listing with `set` and `drive` over `HostValue` and `At`; `CompiledDesign`; the state machine; `RunOutcome` | 1 |
| B-3 | Chapter 15 "The command line"; the error table | "nine analyses"; the codes `P0012` to `P0016` as they land | 1, then each merge |
| B-4 | The host chapter | A host that waits, reads, forces and continues, in Rust and Python; `reach` and what fusion reports | 2 |
| B-5 | Chapter 15 | One `sp` run, one `fourier` run, one operating-point variable | 3 |
| B-6 | The host chapter and chapter 15 | A two-axis sweep, a Monte Carlo run, an optimization | 4 |
| B-7 | The host chapter | One gradient run of the `Comparator` of §23.3 | 5 |
| B-8 | The params section | A default that tracks, pins and is unset | 6 |
| B-9 | The Python chapter | `await` over `run_until` | 7 |

Every Book change ends with the Book artifact republished and the user's Book review before the merge (the project's Book review gate).

### `docs/abi/`

| # | Where | Amendment | Merge |
| - | ----- | --------- | ----- |
| A-1 | none required | F1: §12 already allows instances on different threads and forbids mutable global state. Q18 (c) keeps the ABI at 1.0 | - |
| A-2 | Part IV §12, optional | A note that a host may hold many circuits over one loaded library, each on its own thread, citing §12.2. Clarifying, not normative | 4 |

### Repository records

| # | Where | Amendment | Merge |
| - | ----- | --------- | ----- |
| R-1 | `.specs/STATE.md` | A decision entry for this feature: the cut, Q2, Q19, Q21, the AFK decisions. MD-18 amended for structural params in a batch | 1, 4 |
| R-2 | `GAPS.md` | Rows closed per merge as the criteria say; new rows with an owner for each refusal this feature adds (`Method::Gradient` before merge 5; an unnamed fused-private path, owner `fusion-widening`) | each |
| R-3 | `crates/piperine-python/tests/host_surface.tsv`, `api_cases.tsv` | In the same merge as the Rust item, every merge | each |
| R-4 | `crates/piperine-language/tests/support/code_owners.tsv` | `E0807` to `E0809` leave the list of codes no source raises | 5 |
| R-5 | `ROADMAP.md` | `host-improvements` in the order; forward sensitivities. Done with this spec | now |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| HIM-01 | Merge 1, P1: Names without the prefix | Design | In Design |
| HIM-02 | Merge 1, P1: A design compiled once | Design | In Design |
| HIM-03 | Merge 1, P1: The session is a state machine | Design | In Design |
| HIM-04 | Merge 1, P1: One form of action | Design | In Design |
| HIM-05 | Merge 1, P1: A borrowed, read-only sink | Design | In Design |
| HIM-06 | Merge 1, P1: One place for what a run leaves | Design | In Design |
| HIM-07 | Merge 1, P2: The public surface | Design | In Design |
| HIM-08 | Merge 1, P2: A failure's code is a type | Design | In Design |
| HIM-09 | Merge 1, P2: One table of request keys | Design | In Design |
| HIM-10 | Merge 1, P2: Determinism is the contract | Design | In Design |
| HIM-11 | Merge 1, P1: The Python mirror of the cut | Design | In Design |
| HIM-12 | Merge 1, P1: The command line after the cut | Design | In Design |
| HIM-13 | Merge 1, P2: The documents after the cut | Design | In Design |
| HIM-14 | Merge 2, P1: Run until something happens | Design | In Design |
| HIM-15 | Merge 2, P1: What a host waits on | Design | In Design |
| HIM-16 | Merge 2, P1: Read at an instant | Design | In Design |
| HIM-17 | Merge 2, P1: Act only while stopped | Design | In Design |
| HIM-18 | Merge 2, P1: Force and release a discrete carrier | Design | In Design |
| HIM-19 | Merge 2, P1: Force and release a node | Design | In Design |
| HIM-20 | Merge 2, P1: Fusion under the host's reach | Design | In Design |
| HIM-21 | Merge 2, P1: Continued transients | Design | In Design |
| HIM-22 | Merge 2, P2: An analysis at the last instant | Design | In Design |
| HIM-23 | Merge 2, P1: Cancel a run | Design | In Design |
| HIM-24 | Merge 2, P2: The buck's first scenario | Design | In Design |
| HIM-25 | Merge 2, P1: The Python mirror of the live session | Design | In Design |
| HIM-26 | Merge 2, P3: The documents of the live session | Design | In Design |
| HIM-27 | Merge 3, P1: S-parameters | Design | In Design |
| HIM-28 | Merge 3, P1: Fourier | Design | In Design |
| HIM-29 | Merge 3, P1: Distortion from the steady state | Design | In Design |
| HIM-30 | Merge 3, P2: Operating-point variables | Design | In Design |
| HIM-31 | Merge 3, P2: The small gaps | Design | In Design |
| HIM-32 | Merge 3, P1: The shells of the analyses | Design | In Design |
| HIM-33 | Merge 4, P1: Sweeps over several axes | Design | In Design |
| HIM-34 | Merge 4, P1: A structural param in a batch | Design | In Design |
| HIM-35 | Merge 4, P1: Monte Carlo | Design | In Design |
| HIM-36 | Merge 4, P1: A point's failure is a value | Design | In Design |
| HIM-37 | Merge 4, P1: Optimization | Design | In Design |
| HIM-38 | Merge 4, P3: Yield optimization | Design | In Design |
| HIM-39 | Merge 4, P1: The shells of the batches | Design | In Design |
| HIM-40 | Merge 4, P1: Batches on several threads | Design | In Design |
| HIM-41 | Merge 5, P1: Which params have a gradient | Design | In Design |
| HIM-42 | Merge 5, P1: Gradients at an operating point | Design | In Design |
| HIM-43 | Merge 5, P1: Gradients along a transient | Design | In Design |
| HIM-44 | Merge 5, P1: No gradient, named | Design | In Design |
| HIM-45 | Merge 5, P1: The trajectory does not move | Design | In Design |
| HIM-46 | Merge 5, P2: Reading gradients | Design | In Design |
| HIM-47 | Merge 5, P2: Optimization by gradients | Design | In Design |
| HIM-48 | Merge 6, P1: A default follows the param it reads | Design | In Design |
| HIM-49 | Merge 6, P1: Pin and unset | Design | In Design |
| HIM-50 | Merge 6, P2: The shells of live defaults | Design | In Design |
| HIM-51 | Merge 7, P3: `await` on a run | Design | In Design |

**Coverage:** 51 total (merge 1: 13, merge 2: 13, merge 3: 6, merge 4: 8, merge 5: 7, merge 6: 3, merge 7: 1), 0 mapped to tasks (tasks pending).

---

## Dependencies

| Depends on | For | State |
| ---------- | --- | ----- |
| `digital-performance` | `FusionExclusion`, `RequestOptions` host-only fields, streaming files, `SinkInterest` | about to merge |
| `interpreter-removal` | `Backend` and every "WHERE the interpreter backend exists" criterion | runs first |
| `front-end-scaling` | the build path `CompiledDesign::build` wraps | runs first |
| `spec-closure` + `conformance` | the language and the core closed (ROADMAP order) | runs first |
| `solver-hygiene` HYG-04, HYG-13 | exact re-entry | delivered (F3) |
| `host-ii`, `params-and-io`, `analog-operators`, `python-host` | actions, node sources, `noise`, the Python gate | delivered |

## Success Criteria

- [ ] Merge 1 lands with every twin, golden and command-line output unchanged, and no later merge breaks a host written against it.
- [ ] The buck's S1 runs as a Rust and a Python host test with waits, inside SPEC §10's limits.
- [ ] A suspended, a continued, a fused-with-`reach` and a gradient run each equal their plain run, byte for byte where the criteria say so.
- [ ] A 1000-draw Monte Carlo builds once and gives the same bytes on 1 and 8 threads.
- [ ] `GAPS.md` no longer lists H1 (rest), H2 (rest), H3, H4 (operating-point variables), H6, H7, H8, H14, H16, H17, H19 and L61.
- [ ] `host_surface.tsv` has no stale row after any merge.
