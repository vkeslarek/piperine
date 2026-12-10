# Interpreter Removal Specification

**Status**: REFINED 2026-12-10 (Specify, Design, Tasks), approved. Placed right after `digital-performance`
by the user. Design: `design.md`; tasks: `tasks.md`. The tree read is `feature/digital-performance-refine` at
`f7aed7c08`; the branch is rebased onto `main` after that feature merges, and T1 re-takes every path first.

**Approved**: 2026-12-10 - user: "Coloca a interpreter-removal logo depois dessa aqui e aproveita e faz um cleanup na API e remove o backend de todo canto... Vai ser sempre compilado. Pode passar um Fable e deixar pronto para tu engatilhar antes da spice models parte 1" (the user delegated the refine and the start; decisions A1 to A13 stay marked for the user's review; on 2026-12-10 the user also let the merge go ahead before the Book review: "O book eu reviso amanhã... Como é só documentação, não impede o merge ok?").

**Refined by an agent while the user was away.** The user's request is quoted below. Every product decision the
refinement took is in "Assumptions & Open Questions" as a question, its options and the option taken, each marked
**AFK decision 2026-12-10, approved by the orchestrator, for the user's review**. The user's approval is
recorded above, in the user's words.

## Goal (user, 2026-12-10)

"Coloca a interpreter-removal logo depois dessa aqui e aproveita e faz um cleanup na API e remove o backend de
todo canto... Vai ser sempre compilado."

Three things follow. The crate `piperine-interpreter` leaves the repository. The concept of a backend leaves
every surface: a design is always compiled (IR, Rust, `rustc`, device library). What becomes dead in the host
API once there is one way to run is removed, and nothing more: the host redesign is the later feature
`host improvements`.

## Problem Statement

The interpreter was the first way to run an IR and has been frozen at the M1 analog subset since 2026-11-15
(R1 of `.specs/features/codegen/context.md`, `GAPS.md` §4.7). It refuses every digital, mixed and amended form
by name, so it runs 10 of the 23 ngspice twins and none of the buck. It still costs: 4 895 lines (2 140 of
source, 2 755 of tests), a refusal arm for every new IR form, a `Backend` choice threaded through the command
line, the run table, the environment, the Rust host, the Python host, the parity harness, 51 Book listings and
three Book sections, and refusal texts that tell a user to "use --backend rust". One production path of the
host reads its walk: `Evaluated` in `crates/piperine-api/src/params.rs`.

A second way to run that nobody extends is no oracle for what the language has become. It is removed, and the
behaviour its tests held by closed form keeps a test on the compiled path.

### What uses the interpreter today (read at `f7aed7c08`)

| Use | Where | Kind |
| --- | ----- | ---- |
| `Interpreter::new` behind `Backend::Interpreter` | `piperine-api/src/session.rs` (`Session::bind`) | production |
| `InterpreterWalk`, `InterpreterDual`, `WalkValue` in `Evaluated` | `piperine-api/src/params.rs`, used by `Session::describe` (`piperine info`) | production |
| `Interpreter` in `Bench`, the default of `Bench::load` and `OperatingPoint::compare` | `piperine-parity/src/bench.rs`, `operating_point.rs` | test harness |
| `InterpreterDual` as `Reference` | `piperine-transpile/src/runtime/real.rs` (`#[cfg(test)]`) | unit test |
| `Interpreter` in `Both` | `piperine-transpile/tests/analog/backend_pair.rs` (`differential.rs`, `residue.rs`) | differential test |
| `Interpreter` | `piperine-transpile/tests/compile/compiled.rs`, `tests/digital/fused_library.rs` | differential test |
| `Interpreter` as the supplier of modules | `piperine-plan/tests/circuit/shared.rs` | test |
| The crate's own target and unit tests | `piperine-interpreter/tests/interpreter/` (57 tests), `src/` (15 tests) | tests |

Dependencies in manifests: `piperine-api` and `piperine-parity` (`[dependencies]`), `piperine-transpile` and
`piperine-plan` (`[dev-dependencies]`), the workspace `members` and `default-members`.

`Evaluated` is reached only on an interpreter request. On a compiled request `Session::describe` already builds
the library whenever the request sets a param that a placement derives from, and calls the generated derive
functions (MD-69); otherwise no derive function is called at all.

## Goals

- [ ] `piperine-interpreter` is in no manifest, no source file and no guard table.
- [ ] No surface offers a choice of how a design runs: no flag, variable, key, keyword, type, method or text.
- [ ] Every behaviour an interpreter test held by a closed form or a spec rule is held by a test on the plan or
      on the compiled path; every differential test that is removed is listed with what still covers it.
- [ ] The Book, `CLAUDE.md`, `ARCHITECTURE.md`, `README.md`, `GAPS.md`, `ROADMAP.md` and `.specs/STATE.md`
      describe one path.
- [ ] No number of a run moves: tables, records, diagnostics, goldens and parity results stay as they are.

## Non-negotiables

- No tolerance is retuned. `crates/piperine-parity/src/contract.rs` loses the `backend` label of a `Point` and
  nothing else.
- No assertion is weakened. A test whose only subject is the interpreter or the choice of a backend is removed
  with it, and the commit says so. A test that ran on both keeps every assertion on the compiled design.
- A refusal stays loud and by name (CLAUDE.md rule 2). No refusal text names something that no longer exists.
- The dependency arrows of `CLAUDE.md` hold; the sub-solvers and the ABI are not edited beyond comments.
- The POM, the IR, the plan, the generated code and `docs/abi/` do not change.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| The host redesign (`host improvements`) | Its model is being drawn now; this feature removes what is dead and renames nothing that redesign will decide |
| Renaming `Failure::Backend`, `BackendError` and the failure kind `backend` | A2: it is a failure taxonomy, not the choice of a backend; `host improvements` owns it |
| A new second implementation or a new oracle for digital behaviour | `conformance` owns U1, U2, U4, U6, U8, U9 |
| `live-param-defaults`, `E0803`, structural params | Unchanged; `Params`/`Derive` keep their rules |
| The linear solver's `solve_with_backend` names in `piperine-analog-solver` | Another concept (the linear algebra library); not a way to run a design |
| Older `.specs/features/*` folders | History. Only the proofs a guard reads are repointed or retired |
| `docs/spec/` normative text | It defines no backend choice (§3.6.1 leaves `[run]` to the host); nothing to amend |
| `docs/abi/` | It names neither a backend nor the interpreter |

---

## Assumptions & Open Questions

Each row is a question the refinement had to answer, its options and the option taken.
Every row is an **AFK decision 2026-12-10, approved by the orchestrator, for the user's review**.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| A1. Who evaluates a derived param when `piperine info` sets a param? Options: (a) a small evaluator over IR expressions in `piperine-plan` or `piperine-api`; (b) the compiled derive functions only; (c) keep the walk as a module of the api | (b). `Evaluated` is deleted. `Session::describe` keeps today's compiled rule: it builds the library when the request sets a param and the plan has a binding, and calls `piperine_derive_3` | It is what a compiled request already does, so it adds no code and no second semantics. (a) and (c) keep a second evaluator of expressions, f64 and bool only, which is a second backend under another name | n (AFK) |
| A2. Does `Failure::Backend` (Python `BackendError`, kind `backend`) keep its name? Options: (a) keep, reword its text; (b) rename now | (a) | The variant is the host's catch-all for "the design cannot be built, bound or run" (about 60 sites). A new name is a decision of the failure taxonomy, which `host improvements` redraws. Flagged for the user: the word survives here and only here | n (AFK) |
| A3. What does the first line of `piperine run` and `piperine info` print? Options: (a) drop `, backend rust`; (b) keep it as a constant | (a): `run <name>: <analysis>, top <Top>` and `info <name>: top <Top>` | A constant that names a choice nobody has is noise. It moves 51 Book listings, one README listing and the release workflow's smoke check | n (AFK) |
| A4. What happens to `--backend`, the run key `backend`, `PIPERINE_BACKEND` and the Python keyword `backend`? Options: (a) refuse like any unknown flag, key or keyword; (b) accept `rust` and ignore it for one release | (a). The flag is an unknown argument (exit 2), the key is `P0010` naming it among the unknown keys, the keyword is `P0010` as any unknown keyword; the variable is not read | Fail loud, no special case. The project has no released manifest to stay compatible with: `examples/` and `tests/` hold no `backend` key | n (AFK) |
| A5. What replaces `RuntimeSelection` and `SelectionError`? Options: (a) remove both, a host calls `Settings::from_environment()`; (b) keep `RuntimeSelection` holding the settings alone | (a) | With no backend to select, the type is `Settings` under another name. The Book's claim `host~4e546992` is rewritten | n (AFK) |
| A6. The differential tests are removed. Is the bit-for-bit second implementation of the analog functions replaced? Options: (a) no: ngspice parity, the partials verifier, the goldens and closed-form tests hold the compiled path; (b) keep a test-only reference evaluator | (a), with every interpreter test that asserts a closed form or a spec rule moved to the plan or to the compiled modules (design.md "Oracle coverage") | A test-only evaluator is the interpreter again and must follow every new form or stay frozen. The hole that is left is named in `GAPS.md` U9 | n (AFK) |
| A7. The parity harness runs 22 ngspice comparisons on both backends and four harness tests on the interpreter alone. What do they run on? | The compiled design, under the same `ToleranceContract`. If a twin leaves its contract on the compiled design, the task stops and reports; nothing is retuned | The compiled leg of each of the 22 already passes in the same test. The four harness tests never ran compiled: T-level risk, named in design.md | n (AFK) |
| A8. `parity_oracles.tsv` is a floor ("not reduced"). Seven rows name tests about the backend choice or the agreement of the two | Five rows leave with their tests (four of `piperine-parity`, one of `piperine-cli`) and two follow the rename of their test, in the `test(guards)` commit of the phase, which lists them | Their subject no longer exists. No row that compares with ngspice leaves | n (AFK) |
| A9. How far does "remove the backend from every corner" reach in comments and prose? | Outside `.specs/`, the words `backend` and `interpreter` stay only in: `Failure::Backend`, `BackendError`, the kind `backend` and their docs; the linear solver's `*_with_backend` and the log filter comment of `piperine-solver`; the Python interpreter; `data/dictionary.txt` | A measurable rule. Comments that say "the compiled backend" or "both backends" are reworded to name the transpiler or the compiled design. The four twin sources whose `//!` header names the interpreter get the comment reworded and nothing else; their goldens do not move | n (AFK) |
| A10. The Book defines the backend choice (chapters `cli`, `compiler`, `structure`, `host`); the spec does not. Who approves the Book amendment? | The orchestrator, AFK; the user reviews the Book before the merge (last task) | CLAUDE.md rule 1: the Book binds, so its change is an amendment and not a cleanup | n (AFK) |
| A11. `SessionBuilt::Interpreted` and `built: interp, nothing to compile` | Removed; `SessionBuilt` is `Compiled` or `Cached` | Vestigial with one path | n (AFK) |
| A12. Is a guard added so the crate or the flag cannot come back? | No. The checks of this feature are grep lines of `tasks.md` and the existing guards (`default_members`, `dependency_graph`, `structure`) | `code-clarity` retired the guards against a past architecture ("no way back to it"); the same rule applies | n (AFK) |
| A13. `Modules` (plan) and `Derive` (api) keep one production implementor each | Both stay. `Modules` is the arrow that keeps `piperine-plan` below `piperine-transpile`; `Derive` is the seam the unit tests of `Params` use. `Params` takes `&dyn Derive`, not an `Option` | Removing them inverts a dependency or loses unit tests. The `Option` goes: there is always a library when a derive is needed | n (AFK) |

**Open questions:** none - all resolved or logged above.

---

## User Stories

### P1: The crate is gone (IR-P1) ⭐ MVP

**User Story**: As a maintainer, I want `piperine-interpreter` out of the workspace so that a new IR form costs
one implementation.

**Why P1**: It is the request.

**Acceptance Criteria**:

1. The workspace SHALL hold no directory `crates/piperine-interpreter` and no member of that name in `Cargo.toml` (`members`, `default-members`) or `Cargo.lock`.
2. The repository SHALL hold no `piperine-interpreter` or `piperine_interpreter` text outside `.specs/`.
3. WHEN `cargo build --workspace --all-targets` runs THEN the build SHALL finish with zero warnings.
4. The guards of `piperine-repository-guards` (`boundaries`, `structure`, `suite`, `worklists`, `proof_ledger`, `documentation`, `naming`, `ownership`) SHALL pass with no row naming the crate, the after table of `suite-report.md` holding its row at zero.

**Independent Test**: `git grep -n piperine.interpreter -- ':!.specs'` prints nothing; the build and the guards pass.

---

### P1: A design is always compiled (IR-P2) ⭐ MVP

**User Story**: As a user of the command line, the Rust host or the Python host, I want one way to run a design
so that no flag, key or failure text asks me to choose.

**Why P1**: It is the request: "remove o backend de todo canto... Vai ser sempre compilado".

**Acceptance Criteria**:

1. The crate `piperine-api` SHALL export no `Backend`, no `RuntimeSelection`, no `SelectionError`, no `Session::backend`, no `SessionBuilt::Interpreted`, no `FusionOff::Interpreter`, and no `backend` field in `RunSpec`, `RequestOverrides` or the run table's keys.
2. WHEN `piperine run` or `piperine info` succeeds THEN its first line SHALL be `run <name>: <analysis>, top <Top>` or `info <name>: top <Top>`, with no backend in it.
3. IF `--backend` is given to any command THEN the command line SHALL refuse it as an unknown argument with exit code 2.
4. IF a run of `Piperine.toml` holds the key `backend` THEN the request SHALL be refused with `P0010` naming `backend` as an unknown key.
5. IF `piperine.Session` or `Project.session` is given the keyword `backend` THEN the Python host SHALL raise the `P0010` failure of an unknown keyword, before anything is read.
6. WHILE `PIPERINE_BACKEND` is set to any text the run SHALL give the same output as with the variable unset.
7. The Python package SHALL export no `Backend`, no `session.backend`, and no `built.kind` equal to `interpreted`; `tests/host_surface.tsv` SHALL hold no row for them.
8. WHEN `piperine build` builds a run THEN it SHALL print `built <name>: compiled` or `built <name>: cached` and never an `interp` line.
9. IF `rustc` or the linker is missing THEN the failure SHALL name what is missing and how to provide it, and SHALL not name an interpreter.
10. The fusion report SHALL give the reasons `Asked`, `DeclaredTimePoints` and `SettleEvent` and no other for a run that is not fused.

**Independent Test**: `piperine run step` in `examples/rc` prints `run step: transient, top Step`;
`piperine run step --backend rust` exits 2; the Python `Session(..., backend="rust")` raises `P0010`.

---

### P1: Derived params come from the compiled design alone (IR-P3) ⭐ MVP

**User Story**: As a user of `piperine info`, I want the params a placement derives to show the value a run
uses, computed by the code the run uses.

**Why P1**: It is the one production use of the interpreter's walk; the crate cannot leave before it moves.

**Acceptance Criteria**:

1. WHEN `Session::describe` is given a request that sets a param some placement derives from THEN it SHALL compile the design and show each derived param at the value the generated derive function gives, for every param type the compiled design carries.
2. WHEN `Session::describe` is given a request that sets no param, or a design with no derive binding, THEN it SHALL build nothing and SHALL not ask for the settings.
3. The type `Evaluated` SHALL not exist, and `Params::set`, `changes`, `changes_integer`, `changes_composite` and `changes_exact` SHALL take a `&dyn Derive`.
4. IF a derive is asked of a design that was not compiled THEN the failure SHALL be `E0802` naming the derived param and saying that the design was not compiled, and SHALL not name a backend.
5. WHEN a host sets a param that others derive from on an open session THEN every derived param SHALL be recomputed by the compiled design, as before this feature (MD-69).

**Independent Test**: `piperine info` of a design whose child param is `2 * q`, with `--param Top.q=1500`, lists
the child at 3000; the same request with no `--param` runs no `rustc`.

---

### P1: No behaviour loses its test without a decision (IR-P4) ⭐ MVP

**User Story**: As the owner, I want every test that leaves to be either about the interpreter itself or
replaced, so that the suite proves the same rules on the path that remains.

**Why P1**: "Never weaken an assertion"; a silent loss of coverage is a regression nobody sees.

**Acceptance Criteria**:

1. The file `.specs/features/interpreter-removal/coverage.tsv` SHALL hold one row for every `#[test]` that this feature removes, moves or re-homes: its old place, its fate (`moved`, `kept-compiled`, `removed: only subject`, `removed: differential`), and the test that holds the behaviour afterwards or `-`.
2. WHEN a test asserted a closed form, a shape or a spec rule through the interpreter THEN a test of the same name SHALL assert the same values on `BodyPlan` or on the compiled module.
3. WHEN a parity test ran on both backends THEN it SHALL keep every assertion against ngspice on the compiled design, under the unchanged `ToleranceContract`.
4. The 23 twins of `GAPS.md` U1 SHALL each keep the parity tests that named them.
5. The proofs of other features that named a removed test SHALL each be repointed to the test that replaced it or marked retired with a row in `.specs/features/code-clarity/retired.tsv`, by the `repoint` tool.
6. `GAPS.md` SHALL state the hole that is left: one implementation of every function, held by ngspice parity, the partials verifier, closed forms and goldens, with no second implementation (U9), and no oracle for digital behaviour beyond the event engine for a fused run (U2).

**Independent Test**: every row of `coverage.tsv` with a replacement names a test that `cargo test` runs; the
`proof_ledger` guard passes.

---

### P2: The documents describe one path (IR-P5)

**User Story**: As a reader of the Book and of the repository's documents, I want them to describe what the
tool does.

**Why P2**: The code is correct without it; the documents of record are not.

**Acceptance Criteria**:

1. The Book SHALL hold no section "Two backends", no `--backend`, no `PIPERINE_BACKEND`, no `backend` key or keyword, no `interp` scenario, and no crate row or diagram node for the interpreter.
2. WHEN a Book listing shows the output of `piperine run` or `piperine info` THEN its first line SHALL be the line the binary prints (IR-P2 AC 2), held by the same tests as today.
3. Every block and claim row of `tests/book/inventory.tsv` SHALL match the Book, and no row SHALL be left for a block or a sentence that is gone.
4. `CLAUDE.md`, `ARCHITECTURE.md` and `README.md` SHALL describe the pipeline with one step between the plan and the ABI and SHALL list no interpreter crate.
5. `GAPS.md` §1, §4.7, V21, U2 and U9, `ROADMAP.md` and `.specs/STATE.md` (a new MD that supersedes R1 and the interpreter sentences of MD-63 and MD-69) SHALL state that a design is always compiled.
6. WHEN the Book has changed THEN the Book artifact SHALL be republished and the user SHALL review the Book before the merge.

**Independent Test**: the Book tests (`book`, `piperine-cli --test book`, `spec_structure`, `test_book.py`) pass;
`grep -ci backend docs/book/content.html` counts only the lines of the `Backend` failure.

---

## Edge Cases

- IF `piperine info` is given a param of a type other than `f64` or `bool` that a placement derives from THEN it SHALL show the derived value (the walk refused it; the compiled design carries it).
- IF `rustc` is missing and `piperine info` needs a derive THEN the failure SHALL be the compiler's own `Failure::Backend`, as `piperine run` gives it.
- WHEN a run is fused or unfused THEN the fusion report SHALL be what it was for a compiled run.
- IF a twin measured on the interpreter alone (the four harness tests) differs on the compiled design beyond its contract THEN the task SHALL stop and report the figures; no tolerance moves.
- WHEN the after table of `suite-report.md` is re-pinned THEN the row `piperine-interpreter` SHALL stay with zeros, since the before table holds it.

---

## Implicit-requirement sweep

| Dimension | Resolution |
| --------- | ---------- |
| Input validation & bounds | IR-P2 AC 3, 4, 5: the removed flag, key and keyword are refused by the existing unknown-name rules |
| Failure / partial-failure states | IR-P2 AC 9, IR-P3 AC 4: failure texts name nothing that is gone |
| Idempotency / retry | N/A because nothing stateful is added |
| Auth boundaries & rate limits | N/A because the tool has none |
| Concurrency / ordering | N/A because no run path changes |
| Data lifecycle / expiry | N/A because the compile cache is untouched |
| Observability | IR-P2 AC 2, 8, 10: what a run prints about how it was built |
| External-dependency failure | IR-P2 AC 9: `rustc` and the linker |
| State-transition integrity | N/A because a session's life is unchanged |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| IR-01 | IR-P1 AC 1, 2, 3: the crate and its manifests | Tasks | In Tasks |
| IR-02 | IR-P1 AC 4: the guards | Tasks | In Tasks |
| IR-03 | IR-P2 AC 1, 10: the Rust host surface | Tasks | In Tasks |
| IR-04 | IR-P2 AC 2, 3, 4, 6, 8: the command line and the run table | Tasks | In Tasks |
| IR-05 | IR-P2 AC 5, 7: the Python host | Tasks | In Tasks |
| IR-06 | IR-P2 AC 9: the compiler's failure texts | Tasks | In Tasks |
| IR-07 | IR-P3 AC 1 to 5: derived params | Tasks | In Tasks |
| IR-08 | IR-P4 AC 1, 2: the coverage ledger and the re-homed tests | Tasks | In Tasks |
| IR-09 | IR-P4 AC 3, 4: parity on the compiled design | Tasks | In Tasks |
| IR-10 | IR-P4 AC 5: proofs of other features | Tasks | In Tasks |
| IR-11 | IR-P4 AC 6, IR-P5 AC 5: GAPS, ROADMAP, STATE | Tasks | In Tasks |
| IR-12 | IR-P5 AC 1, 2, 3: the Book and its inventory | Tasks | In Tasks |
| IR-13 | IR-P5 AC 4: CLAUDE.md, ARCHITECTURE.md, README.md | Tasks | In Tasks |
| IR-14 | IR-P5 AC 6: the artifact and the user's review | Tasks | In Tasks |

**Coverage:** 14 total, 14 mapped to tasks, 0 unmapped.

---

## Sources

- The user's request of 2026-12-10, quoted under "Goal".
- `CLAUDE.md` - the code rules, the gate policy, the Book rule.
- `GAPS.md` §1, §4.7, V21, U2, U9; `ROADMAP.md` (`conformance` owns U1, U2, U4, U6, U8, U9).
- `.specs/STATE.md` MD-63 (the two backends share the plan), MD-69 (derive functions; the interpreter refuses), `.specs/features/codegen/context.md` R1 (the interpreter is frozen).
- `docs/spec/part_i_values.md` §3.6.1 - the `[run]` table belongs to the host; the spec defines no backend.
- `docs/book/content.html` chapters `cli`, `compiler`, `structure`, `host` - the documents that define the choice today.
- `.specs/features/code-clarity/retired.tsv` and `crates/piperine-repository-guards/src/repoint.rs` - how a proof is repointed or retired.

---

## Success Criteria

- [ ] `git grep -il "piperine.interpreter" -- ':!.specs'` is empty and the workspace builds with zero warnings.
- [ ] No host surface names a backend; the only `backend` left is the failure kind (A2).
- [ ] `coverage.tsv` accounts for every test touched; the full suite, the parity run with ngspice and the buck targets pass once at the end with no tolerance and no golden number moved.
- [ ] The Book is republished and reviewed by the user before the merge.
