# Test Suite Speed Specification

**Approved**: 2026-12-10 - user: "coloca um Fable para analisar os testes. Precisamos de um conjunto de testes de cobertura que seja expressivo mas que rode muito mais rápido que isso. Só parando um teste hoje é tapa buracos, precisa rever, eliminar testes, substituir testes que não fazem mais sentido existir, mergear testes e desabilitar os super pesados. Da análise, já faz essa alteração dos testes pq senão cada feature vai demorar 2 dias para fechar, sendo 1 dia inteiro só de gate! Ridículo, fora do normal isso!"

The user asked for the analysis and the change in one go, so the quote above approves the spec and the
tasks. Every judgement the feature took on the user's behalf is in "Assumptions & Open Questions", marked
for the user's review.

## Problem Statement

The full gate of a feature takes a working day: `cargo test --workspace` 74 to 93 minutes, then
`cargo test -p piperine-parity -- --nocapture` 48 to 53 minutes, then the buck targets 19 to 31 minutes, then
the feature's `check_proofs.py`, which runs the same targets again. The opt-in digital benches took hours
inside a verification. Some tests carry wall-clock bounds that fail when another lane loads the machine.

The measured profile (design.md) says where the time goes, and most of it proves nothing:

- the parity stage runs, a second time, the twelve targets the workspace stage has just run;
- every `cargo test` starts with an empty compile cache, so each design is compiled by `rustc -C opt-level=2`
  again, and the cache meant to be one per run is one per package (the target directory moved under cargo's
  new layout), while about a hundred tests build into a directory of their own and compile the ABI library
  again each;
- the front end (`piperine-language`, `piperine-ir`, `piperine-plan`, `piperine-transpile`) is built
  unoptimized, and a third of the suite's time is the front end parsing and checking the standard library
  once per test;
- a few tests loop over a whole corpus on one thread, or assert a wall-clock bound.

## Goals

- [ ] The full gate (build, the whole suite with ngspice, the buck stage) runs in 20 minutes or less of wall
      clock on the reference machine (12 threads, 24 GB) with a warm compile cache, measured once at the end.
- [ ] Every behaviour the suite proves at the base commit is still proven, by a test that asserts the exact
      value it did; each test that left the default run has a ledger row.
- [ ] A per-task slice (`cargo test -p <crate> --test <target>`) is no slower than before.
- [ ] Every repository guard is green.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| A change to a tolerance, to `ToleranceContract` or to a twin golden | the constraint of the request: ngspice parity stays as strict as it is |
| A change to what a design computes (solver, runtime, printer, lowering) | this feature moves tests, not behaviour |
| Shorter build time of the workspace itself | the user's metric is test time (`suite-report.md`, user 2026-11-26) |
| The Python wheel tests (`maturin` + `pytest`) | outside `cargo test --workspace`; not named in the request |
| CI minutes | CI is manual (`.github/workflows/ci.yml`) |
| Rewriting other features' tasks, beyond repointing the proofs whose test moved | their history stays |

---

## Assumptions & Open Questions

Each row is a judgement taken for the user while away; all are for the user's review.

| Assumption / decision | Chosen default | Rationale | Confirmed? |
| --------------------- | -------------- | --------- | ---------- |
| A1. May the compile cache of the tests outlive a `cargo test`? | Yes: one cache under the target directory, kept between runs, bounded in size | The cache key is the hash of the generated source, the runtime, the ABI sources, the compiler version and the flags, so an entry that is found is the library `rustc` would build again. The first run after a change to the printer or the runtime is cold; `rm -rf <target>/piperine-compile-cache` forces a cold run | y - AFK decision 2026-12-10, for the user's review |
| A2. Is the 20 minute goal for a warm or a cold cache? | Warm, with the cold figure measured and reported beside it | A feature's own per-task runs warm the cache before its gate; a cold gate happens after a printer or runtime change and is reported, not hidden | y - AFK decision 2026-12-10, for the user's review |
| A3. May the front-end crates be optimized in the dev profile? | Yes, `opt-level = 2`, as the solver crates and `piperine-numbers` already are | The manifest's own reasoning: Rust has no fast-math and overflow checks stay on, so results are the same; the cost is build time, which the user ruled out as a metric | y - AFK decision 2026-12-10, for the user's review |
| A4. What happens to a test that asserts a wall-clock bound? | The bound stays where it is, at its value; the one bound whose clock also held a `rustc` build of a design that is no part of its claim (`a_transient_with_an_array_no_analog_function_reads_stays_sparse`, 30 s) starts its clock after the build. The timed benches (`digital_bench`, `fusion_bench`) stay on demand | Same bound over less work is a stricter assertion, and it no longer fails when a loaded machine compiles slowly; loosening it would weaken it. The other bounds are over milliseconds of work with seconds of margin | y - AFK decision 2026-12-10, for the user's review |
| A5. Does the separate parity stage stay? | No: `cargo test --workspace` runs every parity target with ngspice, and a missing ngspice fails them (`Ngspice::from_environment`); the second run printed the same results | It is the same executables run twice | y - AFK decision 2026-12-10, for the user's review |
| A6. When is a test deleted rather than kept? | Only when another test asserts the same values on the same input (ledger fate `merged`), or its subject no longer exists (`obsolete`) | The request allows deletion; the constraint forbids losing a claim | y - AFK decision 2026-12-10, for the user's review |
| A7. Does the buck stage stay in the gate? | Yes, for the features `examples/buck/README.md` already names; its heaviest target is cut to what fits the budget and the rest runs by name | The buck is the strongest oracle of the repository | y - AFK decision 2026-12-10, for the user's review |

**Open questions:** none - all resolved or logged above.

---

## User Stories

### P1: One gate, no command twice ⭐ MVP

**User Story**: As the person closing a feature, I want one written gate whose stages do not repeat each
other, so that the gate costs minutes.

**Why P1**: The duplicate parity stage alone is 50 minutes.

**Acceptance Criteria**:

1. The gate policy of `CLAUDE.md` SHALL name the stages of the full gate as: the build line with the `--no-run` lines, `cargo test --workspace` once, and the buck stage of `examples/buck/README.md`.
2. The gate policy of `CLAUDE.md` SHALL NOT name `cargo test -p piperine-parity -- --nocapture` as a stage.
3. IF `ngspice` is not on `PATH` and `PIPERINE_NGSPICE` is unset THEN a parity test of `cargo test --workspace` SHALL fail naming ngspice.
4. WHEN the full gate runs on the reference machine with a warm compile cache THEN its recorded wall clock SHALL be 1200 seconds or less.

**Independent Test**: Run the three stages in order with `time`; read the sum.

---

### P1: A design is compiled once ⭐ MVP

**User Story**: As a developer running a target again, I want the libraries the last run built to be reused,
so that a run pays `rustc` only for the designs that changed.

**Why P1**: `rustc` on generated designs is the largest single cost of the suite.

**Acceptance Criteria**:

1. The compile cache of the tests SHALL be `<target directory>/piperine-compile-cache/generation-<n>`, the same directory for every test executable of every package built into that target directory.
2. WHEN a test process opens the cache and a generation exists that holds 16 GiB or less THEN the process SHALL use the newest generation.
3. WHEN the newest generation holds more than 16 GiB THEN the process SHALL open generation `<n+1>`.
4. WHEN a process opens the cache THEN it SHALL remove every other generation that no running process holds, and every entry of the base directory that is no generation.
5. WHILE a process holds a generation, another process that opens the cache SHALL leave that generation in place.
6. WHEN a test whose subject is not the cache compiles a design THEN it SHALL compile into the shared cache.
7. WHEN a compile finds its library in the cache THEN its report SHALL carry the warnings of the build that made the entry.
8. WHEN a test of the suite compiles a design THEN it SHALL NOT write the user's own cache (`~/.cache/piperine`).

**Independent Test**: Run `cargo test -p piperine-parity --test source_host` twice; the second run starts no `rustc`.

---

### P1: The front end runs optimized in a test build ⭐ MVP

**User Story**: As a developer, I want the tests of the front end to run at the speed of the optimized
code, so that 1 400 tests that parse the standard library take seconds.

**Why P1**: The front end is a third of the suite's time and every other stage pays it too.

**Acceptance Criteria**:

1. The dev profile of the workspace SHALL build `piperine-language`, `piperine-ir`, `piperine-plan`, `piperine-transpile`, `piperine-project`, `piperine-api`, `piperine-language-fixtures` and `piperine-ir-fixtures` at `opt-level = 2`.

**Independent Test**: `cargo test -p piperine-language` before and after; compare the `finished in` lines.

---

### P1: Heavy and timed tests run by name ⭐ MVP

**User Story**: As the person closing a feature, I want the tests that need an idle machine, and the ones
that take minutes each, out of the default run and still runnable by one written command.

**Why P1**: A bound that times a compiler fails under load, and a 20 minute target cannot share a 20 minute gate.

**Acceptance Criteria**:

1. WHERE a test asserts a wall-clock bound on a run, the clock SHALL NOT enclose a `rustc` build that is no part of its claim.
2. The registry `ON_DEMAND_TARGETS` SHALL hold every target declared `test = false`, and a `--no-run` line of `examples/buck/README.md` SHALL compile it.
3. The "On demand" section of `examples/buck/README.md` SHALL give, for every on-demand target, the command that runs it.
4. WHEN a test loops over a corpus of designs THEN it SHALL run the designs on as many threads as the machine offers and report every difference it would have reported on one thread.
5. The "On demand" section of `examples/buck/README.md` SHALL give one command that re-proves the timed checks DP-P6.4 of `digital-performance` alone on the machine.

**Independent Test**: `cargo test --workspace` lists none of the on-demand targets; each README command runs its target.

---

### P1: No claim is lost ⭐ MVP

**User Story**: As the reviewer, I want a ledger that maps every test that left the default run to the test
that holds its claim, so that I can check the suite lost nothing.

**Why P1**: The constraint of the request.

**Acceptance Criteria**:

1. WHEN a `#[test]` that exists at the base commit `8d1e3b9ae` is not defined under the same file and name at `HEAD` THEN `coverage.tsv` SHALL hold a row for it with a fate of `renamed`, `moved`, `merged`, `replaced`, `on-demand` or `obsolete: <why>`.
2. WHEN a row's fate is `renamed`, `moved`, `merged`, `replaced` or `on-demand` THEN the test the row names SHALL be defined in the file the row names.
3. IF a row has an empty fate or names a test no source defines THEN `coverage_check.py` SHALL exit 1 naming the row.

**Independent Test**: `python3 .specs/features/test-suite-speed/coverage_check.py` exits 0; delete a row and it exits 1.

---

### P2: The guards stay green and less fragile

**User Story**: As the next feature's author, I want the repository guards green after this feature, and
the uncited-test list not to go stale when a feature writes its `proofs.md`.

**Why P2**: The ratchet must hold; the stale rows cost every merge a fix commit.

**Acceptance Criteria**:

1. WHEN `cargo test -p piperine-repository-guards` runs at `HEAD` THEN every test SHALL pass.
2. WHEN a document comes to name a test that has a row in `uncited_tests.tsv` THEN the `worklists` guard SHALL still pass; a row SHALL fail the guard only when no source defines its test.
3. WHEN a proof of another feature names a test this feature moved or removed THEN the proof SHALL name the test that holds the claim, or be retired in `retired.tsv`.

**Independent Test**: `cargo test -p piperine-repository-guards`.

---

## Edge Cases

- IF two processes open the cache at once and both find the newest generation full THEN both SHALL open the same new generation.
- IF the base directory holds the per-process folders of the old layout THEN the first open SHALL remove them.
- WHEN an on-demand target is renamed THEN the guard `every_on_demand_target_is_compiled_by_a_no_run_line` SHALL fail until the README names it.

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| TSS-01 | P1: One gate, no command twice | Tasks | Pending |
| TSS-02 | P1: A design is compiled once | Tasks | Pending |
| TSS-03 | P1: The front end runs optimized in a test build | Tasks | Pending |
| TSS-04 | P1: Heavy and timed tests run by name | Tasks | Pending |
| TSS-05 | P1: No claim is lost | Tasks | Pending |
| TSS-06 | P2: The guards stay green and less fragile | Tasks | Pending |

**Coverage:** 6 total, 6 mapped to tasks, 0 unmapped.

---

## Sources

- The user's request of 2026-12-10, quoted in the approval line.
- `CLAUDE.md` "Build and test", "Tests": the gate policy and the suite rules.
- `examples/buck/README.md` "On demand": the on-demand targets.
- `.specs/features/code-clarity/suite-report.md`: the census of the suite and its last idle measurement (1 377 s).
- `.specs/features/interpreter-removal/coverage.tsv` and `coverage_check.py`: the ledger pattern.

---

## Success Criteria

- [ ] The final gate, run once, is 20 minutes or less with a warm cache; the cold figure is reported.
- [ ] `coverage_check.py` exits 0 and every guard is green.
- [ ] No tolerance, golden or frozen corpus changed (`git diff 8d1e3b9ae -- crates/piperine-parity/src/contract.rs tests/fixtures* tests/e2e/twins` is empty).
