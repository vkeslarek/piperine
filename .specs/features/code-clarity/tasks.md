# Code Clarity Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/code-clarity/design.md`
**Status**: Approved
**Approved**: 2026-11-25 - user: "Aprovo o code-clarity. Pode engatilhar ele para desenvolver em seguida das correçoes do nested-reach"
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`; `cargo test -p piperine-parity --test buck_whole --test buck_dpwm --test buck_control --test buck_boundary --test buck_power --test buck_supervisor --test buck_closed_loop --no-run 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-api --test buck_long --no-run 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-cli --test buck --test book_buck --no-run 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine --test buck_scenarios --test book_buck --no-run 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`
**Run structure**: `cargo test -p piperine-repository-guards --test structure`
**Run boundaries**: `cargo test -p piperine-repository-guards --test boundaries`
**Run ownership**: `cargo test -p piperine-repository-guards --test ownership`
**Run naming**: `cargo test -p piperine-repository-guards --test naming`
**Run documentation**: `cargo test -p piperine-repository-guards --test documentation`
**Run suite**: `cargo test -p piperine-repository-guards --test suite`
**Run ledger**: `cargo test -p piperine-repository-guards --test proof_ledger`
**Run worklists**: `cargo test -p piperine-repository-guards --test worklists`
**Run refusals**: `cargo test -p piperine-language --test refusals`
**Run stddecl**: `cargo test -p piperine-language --test std_declarations`
> Until T139 renames the crate, the run is `cargo test -p piperine-lang --test std_declarations` (T102 ran it so).
**Run variadics**: `cargo test -p piperine-language --test named_variadics`
**Run specstructure**: `cargo test -p piperine-language --test spec_structure`
**Run srcio**: `cargo test -p piperine-parity --test source_io`
**Run twins**: `cargo test -p piperine-cli --test twins`
**Run golden**: `cargo test -p piperine-transpile --test golden`
**Run book**: `cargo test -p piperine --test book inventory_guard`

The `**Build**` line above is green at the base. Three tasks rewrite it in their own commit: T2 (no `--exclude`), T5 (`cargo test -p piperine-repository-guards --test suite` in place of the hygiene target), T139 (the crate's new name). The `Run` lines name the tree as it stands after T139 and T89; `check_proofs.py` reads them once, after T155.

Executors: Sonnet, except the tasks marked **Opus** (the state partitions, the grammar and solver splits with the most pinned behaviour, the language changes). Opus verifies the feature; an author never verifies their own work.

**Lanes.** design.md "Lanes" is the map: up to three lanes (T, F, K), each a worktree with its own `CARGO_TARGET_DIR` and `TMPDIR`, each owning the paths the table gives it for the wave. A phase merges into the integration branch when its last task is committed; a phase starts from the integration branch. Implementers can stop at any phase boundary: every guard is green there, because what is not done yet is an allowance row.

Rules every task follows (the user's rules, repeated so a worker needs no other file):

- **Environment.** Before any cargo command, in the same command: `CARGO_TARGET_DIR=/var/tmp/piperine-target-<lane> TMPDIR=/var/tmp/piperine-tmp-<lane> CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, the lane letter the coordinator gives. `/var/tmp/piperine-target` is a read-only trap and is never used. Commands run in the foreground; no polling loop; never `pkill` by pattern; never `git stash`; never `cargo clean`. If `df /` passes 90 %, stop and report.
- **Gate policy (user, 2026-11-23).** Per task: the `**Build**` line, `cargo test -p <crate>` for each crate the task touched, and what its `Gate` names. The full suite runs once, in T155. No task runs `cargo test --workspace` before it.
- **Behaviour does not change (CC-09).** Every twin golden, transpile golden, parity target and Book listing stays byte-identical, and no tolerance moves; `crates/piperine-parity/src/contract.rs` is not edited. Only what design.md "What may move" lists may move, under the task it names. A task that would move anything else stops and reports.
- **A refactor task edits no test.** Its proof is the touched crates' existing tests, unedited. The one exception is the call of a `pub` function that became a method, edited in the same commit and named in its body.
- **Tests keep their names.** A merge moves a test into a `mod` named for its former target; a removal has a `replace` or `retire` row in `.specs/features/code-clarity/repoints/T<n>.tsv`, applied with `cargo run -p piperine-repository-guards --bin repoint`. No assertion is weakened; the parity oracles are not reduced.
- **Closing a finding is deleting allowance rows.** A task deletes the rows of `crates/piperine-repository-guards/allowances/<crate>/` and `worklists/` it closed, and adds none.
- **The code follows the spec.** A language change (phases 15 to 17) amends `docs/spec/`, the Book, the corpora and the tests in the same commit, and adds the special case's id to the revision note of `docs/spec/index.md` (CC-11 AC 3).
- **Code clarity.** No free function, tests included; one purpose per type; full words; about 40 lines and 5 parameters is what a reviewer looks for, not a limit; a `///` on every new item; no macro; no `#[allow]`; no `unwrap()`/`expect()` on a path user input reaches.
- One atomic commit per task, message as given, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. No push, no merge outside the integration branch.

---

## Test Coverage Matrix

> Generated from codebase, project guidelines, and spec - confirm before Execute. Guidelines found: `CLAUDE.md` ("Build and test", "Tests", "Code rules"), `AGENTS.md`, `crates/piperine-lang/tests/suite_hygiene.rs`, `.specs/STATE.md` MD-28.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Repository guards (`piperine-repository-guards`) | integration | one test per rule of CC-01, CC-02, CC-03, CC-04, CC-05, CC-07, CC-08, CC-10, CC-12; each guard's own detector has a unit test of a violating and a clean source | `crates/piperine-repository-guards/tests/*.rs` | `cargo test -p piperine-repository-guards` |
| The scan and the ledger (`piperine-repository-guards/src`) | unit | each rule of findings.md Appendix G; each row kind of a repoint map | `crates/piperine-repository-guards/src/*.rs` | `cargo test -p piperine-repository-guards --lib` |
| A refactor of product code (B3, B5, B6, B9) | integration | the touched crates' existing targets, unedited; goldens where the Golden gate applies | `crates/<crate>/tests/*.rs` | `cargo test -p <crate>` |
| A fix of a user-input panic (T24, T26) | integration | one test per site that drives the input and reads the error | the crate's analyses or shape target | `cargo test -p <crate>` |
| A language change (B7, B8) | integration | one acceptance test per spec rule amended, at check, elaboration and run level; the records and generated Rust byte-identical | `crates/piperine-language/tests/{std_declarations,named_variadics}.rs`, `crates/piperine-parity/tests/source_io.rs`, `tests/book/` | `cargo test -p piperine-language --test std_declarations`, `--test named_variadics` |
| Test-suite surgery (B1, B2, B11) | integration | every proof and inventory row names an existing test; the parity oracles are a superset of the base | `crates/piperine-repository-guards/tests/proof_ledger.rs` | `cargo test -p piperine-repository-guards --test proof_ledger` |
| Doc comments, tracking files, `ARCHITECTURE.md` | none | - (build gate; the documentation and structure guards hold the result) | - | build gate only |

## Gate Check Commands

> Generated from codebase - confirm before Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | every task that changes Rust | the `**Build**` line; `cargo test -p <crate>` for each crate whose `src/` or `tests/` the task changed; the `Run` lines its `Done when` names |
| Golden | a task on the path from MSL source to generated bytes, or one that renames a name generated code spells | Quick; `cargo test -p piperine-transpile --test golden`; `cargo test -p piperine-cli --test twins`; `cargo test -p piperine --test book_inventory` (`--test book inventory_guard` after T89) |
| Ledger | a task that removes, moves or merges a test, or renames a crate | Quick; `cargo test -p piperine-repository-guards --test proof_ledger` |
| Build | a task that changes no Rust | the `**Build**` line |
| Final | T155 only | `cargo test --workspace`; `cargo test -p piperine-parity -- --nocapture` with ngspice; `env -u PIPERINE_NGSPICE cargo test -p piperine-parity`; the buck targets of `examples/buck/README.md`; `check_proofs.py code-clarity`; `check_proofs.py <feature>` for every feature with `## Checks` |

---

## Execution Plan

Phases are numbered so that every dependency points to a lower number. Phases of different lanes that share no dependency run at the same time (design.md "Lanes"); tasks within a phase execute in order.

| Wave | Lane T | Lane F | Lane K |
| ---- | ------ | ------ | ------ |
| 0 | | Phase 1 (single) | |
| 1 | Phase 2 | Phase 3 | Phase 4 |
| 2 | Phase 5 | Phases 6, 7 | Phase 8 |
| 3 | Phase 9 | Phase 10 | Phase 11 |
| 4 | Phase 12 | Phase 13 | |
| 5 | | Phase 14 (single), then Phases 15, 16 | Phase 17 (after Phase 14) |
| 6 | | Phase 18 (single), then Phase 19 | Phase 20 (after Phase 18) |
| 7 | | Phase 21 (single), then Phase 22 | Phase 23 (after Phase 21) |
| 8 | | Phases 24, 25 (single) | |

### Phase 1: B0 Ground: the language server leaves, the guards arrive

Runs in single lane.

```
T1 → T2 → T3 → T4 → T5 → T6 → T7 → T8
```

### Phase 2: B1 Lean tests I: prose pins, dead guards, uncited duplicates

Runs in lane T. Starts after T8.

```
T9 → T10 → T11 → T12 → T13 → T14
```

### Phase 3: B4 Refusals have an owner

Runs in lane F. Starts after T8.

```
T15 → T16 → T17 → T18 → T19 → T20 → T21 → T22
```

### Phase 4: B3 Small defects of structure, back end

Runs in lane K. Starts after T8.

```
T23 → T24 → T25 → T26 → T27 → T28 → T29 → T30 → T31 → T32
```

### Phase 5: B2a Device fixtures and the back-end merges

Runs in lane T. Starts after T14.

```
T33 → T34 → T35 → T36 → T37 → T38 → T39 → T40
```

### Phase 6: B6a Owners in `msl/`: lexer, printer, parser

Runs in lane F. Starts after T22.

```
T41 → T42 → T43 → T44 → T45 → T46
```

### Phase 7: B6a Owners in `pom/`, and the front end's small defects

Runs in lane F. Starts after T46.

```
T47 → T48 → T49 → T50 → T51 → T52
```

### Phase 8: B5a Owners in ir, plan, transpile, interp, project, api

Runs in lane K. Starts after T32.

```
T53 → T54 → T55 → T56 → T57 → T58 → T59 → T60 → T61 → T62
```

### Phase 9: B2b IR fixtures, one compile cache, more merges

Runs in lane T. Starts after T40, T62.

```
T63 → T64 → T65 → T66 → T67 → T68
```

### Phase 10: B6b `Checker` split, `types/` regrouped

Runs in lane F. Starts after T52.

```
T69 → T70 → T71 → T72 → T73 → T74 → T75 → T76
```

### Phase 11: B5b Owners in abi, analog-solver, digital-solver, solver

Runs in lane K. Starts after T40, T62.

```
T77 → T78 → T79 → T80 → T81 → T82 → T83 → T84 → T85
```

### Phase 12: B11a The remaining merges

Runs in lane T. Starts after T68.

```
T86 → T87 → T88 → T89 → T90 → T91
```

### Phase 13: B6c `Elaboration` split, `elab/` regrouped

Runs in lane F. Starts after T76.

```
T92 → T93 → T94 → T95 → T96 → T97 → T98 → T99
```

### Phase 14: CC-11 ground: how the compiler finds a `std` item

Runs in single lane. Starts after T91, T99.

```
T100 → T101 → T102
```

### Phase 15: B7 Declare what exists I: traits, core, carriers

Runs in lane F. Starts after T102.

```
T103 → T104 → T105 → T106 → T107 → T108 → T109
```

### Phase 16: B7 II with B8 (b), (c): `Range`, `Iterator`, `Option`, the method catalogue

Runs in lane F. Starts after T109.

```
T110 → T111 → T112 → T113 → T114
```

### Phase 17: B8 (a) Named variadic, `emit`, the reserved streams, `include_str`

Runs in lane K. Starts after T102.

```
T115 → T116 → T117 → T118 → T119 → T120 → T121 → T122 → T123
```

### Phase 18: B9 Names: glossary, one module layout, the IR

Runs in single lane. Starts after T85, T114, T123.

```
T124 → T125 → T126
```

### Phase 19: B9 Names, front end

Runs in lane F. Starts after T126.

```
T127 → T128 → T129 → T130 → T131
```

### Phase 20: B9 Names, back end

Runs in lane K. Starts after T126.

```
T132 → T133 → T134 → T135 → T136
```

### Phase 21: B9 Modules and crates

Runs in single lane. Starts after T131, T136.

```
T137 → T138 → T139 → T140
```

### Phase 22: B10 Words, front end

Runs in lane F. Starts after T140.

```
T141 → T142 → T143
```

### Phase 23: B10 Words, back end

Runs in lane K. Starts after T140.

```
T144 → T145 → T146 → T147
```

### Phase 24: B10 Structure words and the last guards

Runs in single lane. Starts after T143, T147.

```
T148 → T149 → T150 → T151
```

### Phase 25: B11 Close

Runs in single lane. Starts after T151.

```
T152 → T153 → T154 → T155
```

---

## Task Breakdown

### Phase 1 tasks: B0 Ground: the language server leaves, the guards arrive

### T1: Contract: the base, the decision, the numbers

**What**: Check that `main` holds `generics` phase E and that no other feature is landing code (spec Assumption 2); append the next free `MD-n` to `.specs/STATE.md` with the standing rules design.md "Project-level decision" lists; record on the Handoff the base commit and that design.md's five questions are answered (spec Assumptions 13 to 17).
**Where**: `.specs/STATE.md`
**Depends on**: None
**Reuses**: design.md "Tech Decisions"
**Requirement**: CC-09
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] The `MD-n` entry exists and names: the guards crate and its allowances, test support as dev-only crates, one module layout, `LanguageItems`, `Refusal`, MD-28 amended
- [x] The Handoff names the base commit and the five answers

**Tests**: none
**Gate**: build

**Commit**: `docs(specs): code-clarity decision and base`

---

### T2: The language server and the Verilog-AMS extension leave the tree

**What**: Delete `crates/piperine-lang-server` and `editors/vscode` (Q1); remove the crate from `members`; update `CLAUDE.md`, `AGENTS.md`, `README.md`, `GAPS.md` (B3, H13) and `ROADMAP.md` (the `lang-server` feature rebuilds on the POM's reflection); rewrite this file's `**Build**` line to `cargo build --workspace --all-targets …` with no `--exclude`.
**Where**: `Cargo.toml`
**Depends on**: T1
**Reuses**: findings.md §4.3
**Requirement**: CC-03
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `cargo build --workspace --all-targets` prints no warning and no error
- [x] No file of the tree names `piperine-lang-server` or `editors/vscode` outside `.specs/` and `ROADMAP.md`'s `lang-server` row
- [x] `CLAUDE.md` no longer says "never `--workspace` bare"
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `chore: remove the language server and the vscode extension`

---

### T3: The guards crate and the scan

**What**: Create the test-only crate `piperine-repository-guards` with `SourceTree` and `ItemScan` (design.md Components): one `ScannedItem` per file, module, type, field, variant, `impl`, method, free `fn`, nested `fn`, lint attribute and `unwrap`/`expect` call, with file, line, length, doc flag and product-or-test, following `#[cfg(test)] mod x;` and `#[path]` declarations to the file they reach.
**Where**: `crates/piperine-repository-guards/src/item_scan.rs`
**Depends on**: T2
**Reuses**: findings.md Appendix G
**Requirement**: CC-04
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] Unit tests over source strings hold each rule of findings.md Appendix G: a free `fn`, a nested `fn`, `main`, an `extern "C"` function, a `#[test]`, a method of a trait `impl`, a `#[cfg(test)]` inline module, a `#[cfg(test)] mod x;` file, a `#[path]` include, a closure of 15 lines, a documented and an undocumented item
- [x] The crate has no in-tree dependency and `#![deny(missing_docs)]`
- [x] Gate check passes: Quick

**Tests**: unit
**Gate**: quick

**Commit**: `test(guards): the repository scan as a test-only crate`

---

### T4: `ProofLedger`, the `repoint` binary and the ledger guard

**What**: Add `ProofLedger` (design.md Components): it reads every `Run` line, lone `Proof:` command and proof row of `.specs/features/*/{tasks,checks}*.md` and every `covered_by` of `tests/book/inventory.tsv`, applies a map of `move`, `rename-crate`, `replace` and `retire` rows, and is driven by `cargo run -p piperine-repository-guards --bin repoint -- <map.tsv>`; write `data/parity_oracles.tsv` from the base; add the target `proof_ledger`. Rows that are dangling at the base go to `allowances/proof_ledger.tsv` with their feature.
**Where**: `crates/piperine-repository-guards/src/proof_ledger.rs`
**Depends on**: T3
**Reuses**: the skill's `check_proofs.py` matching rule (design.md fact 1)
**Requirement**: CC-12 (AC 5)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `every_proof_names_a_test_that_exists`, `every_inventory_row_names_a_test_that_exists`, `every_retired_check_is_recorded` and `the_parity_oracles_are_not_reduced` pass under `**Run ledger**`
- [x] Unit tests apply one row of each kind to a fixture feature folder and compare the rewritten files byte for byte
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(guards): the proof ledger and its repoint binary`

---

### T5: The workspace guards move to the guards crate

**What**: Move `crates/piperine-solver/tests/{workspace_shape,crate_boundaries}.rs` and `crates/piperine-lang/tests/suite_hygiene.rs` into the guards crate as the targets `boundaries` and `suite`, their free helpers as methods of `SourceTree` (M7); re-point with `repoints/T5.tsv`; rewrite this file's `**Build**` line to run `cargo test -p piperine-repository-guards --test suite`.
**Where**: `crates/piperine-repository-guards/tests/suite.rs`
**Depends on**: T4
**Reuses**: the three moved targets
**Requirement**: CC-03
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `the_dependency_graph_is_the_documented_one` passes under `**Run boundaries**` and encodes the arrows of `CLAUDE.md` "Pipeline"
- [x] Every moved test keeps its name and passes; the hygiene walk now reaches `tests/support/` (the file-scope suppression of `transpile/tests/support/compiled.rs:4` is fixed, not exempted)
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(guards): workspace guards live in the guards crate`

---

### T6: Ratchet guards: owners and structure

**What**: Add `Allowance` and the targets `ownership` and `structure`, each test reading one allowance file per crate seeded by the scan: free functions, free helpers in test code, inherent `impl` blocks away from their type, `#[allow]` attributes, the owner table of design.md (`data/owners.tsv`), crate docs, module names.
**Where**: `crates/piperine-repository-guards/tests/ownership.rs`
**Depends on**: T5
**Reuses**: T3's scan
**Requirement**: CC-04, CC-02, CC-01
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `no_free_function_outside_the_language_exceptions`, `no_free_helper_function_in_test_code`, `an_inherent_impl_lives_with_its_type`, `every_owner_of_the_design_exists_and_has_its_methods` and `no_allow_hides_a_design_problem` pass under `**Run ownership**`
- [x] `every_crate_states_its_purpose_and_module_map` and `no_module_is_named_for_no_concern` pass under `**Run structure**`
- [x] Each fails on a violation its allowance does not list and on a listed row that no longer exists (a unit test of `Allowance` proves both)
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(guards): ratchet guards for owners and structure`

---

### T7: Ratchet guards: names and doc comments

**What**: Add `Glossary` and `Dictionary` (`data/glossary.tsv` from findings.md §1.3 (a) with `eval`, `spec` and `param`, Q2) and the targets `naming` and `documentation`, with per-crate allowances seeded by the scan.
**Where**: `crates/piperine-repository-guards/tests/naming.rs`
**Depends on**: T6
**Reuses**: T6's `Allowance`
**Requirement**: CC-05, CC-10
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `every_declared_name_is_words_or_glossary` and `no_bare_type_name_is_declared_twice` pass under `**Run naming**`
- [x] `every_item_is_documented` and `every_crate_denies_missing_docs` pass under `**Run documentation**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(guards): ratchet guards for names and doc comments`

---

### T8: The numbers before: the suite report and the worklists

**What**: Add `SuiteCensus` and `Worklist`; write `.specs/features/code-clarity/suite-report.md` section `## Before` (targets and tests per crate from the census; run seconds per crate, one serial pass with ngspice, the before values taken from findings.md §3.1 at the inventory base, 2 202 s in all; no build time); seed `worklists/{long_functions,single_implementor_traits,test_only_items,duplicate_tests}.tsv` from the scan with no verdict yet (allowance: all rows open); add the targets `worklists` and the test `no_crate_has_more_targets_than_its_plan` (the plan starts at today's counts).
**Where**: `crates/piperine-repository-guards/tests/worklists.rs`
**Depends on**: T7
**Reuses**: findings.md §3.1, Appendix B
**Requirement**: CC-12 (AC 1, AC 6)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `suite-report.md` `## Before` holds the census columns re-taken at this commit and the `Run s` column from findings.md §3.1 (no build time column)
- [x] `every_long_function_of_the_inventory_has_a_verdict`, `every_single_implementor_trait_is_removed_or_justified`, `every_test_only_item_has_a_verdict` and `every_duplicate_of_the_inventory_has_a_verdict` pass under `**Run worklists**` (open rows are allowance rows)
- [x] `no_crate_has_more_targets_than_its_plan` passes under `**Run suite**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(guards): the suite census, the worklists and the before report`

---

### Phase 2 tasks: B1 Lean tests I: prose pins, dead guards, uncited duplicates

### T9: Guards against a retired architecture leave

**What**: Remove `crates/piperine-solver/tests/removed_surface.rs` (12 tests), the rows of `workspace_shape` about retired crates (7) and the hygiene tests `phdl_corpus_does_not_grow`, `lrm_covers_declarations_are_well_formed`, `no_dead_architecture_identifiers` with their helpers (P3); `repoints/T9.tsv` retires each cited row.
**Where**: `crates/piperine-repository-guards/tests/suite.rs`
**Depends on**: T8
**Reuses**: findings.md §3.4 P3
**Requirement**: CC-12 (AC 2)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] No test is named for a retired crate, PHDL or the Verilog-AMS front end
- [x] `every_retired_check_is_recorded` passes under `**Run ledger**`
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test: remove guards against a retired architecture`

---

### T10: Tracking-file pins leave `docs.rs`

**What**: Remove from `crates/piperine-cli/tests/docs.rs` the tests that pin a sentence of `GAPS.md`, `ROADMAP.md`, `.specs/STATE.md` or `CLAUDE.md` (51 of 60, P1); move the structural ones (`gaps_section_10_lists_exactly_the_owned_codes`, `the_roadmap_is_forward_looking`, the buck README's command lines) to the guards target `suite`; `repoints/T10.tsv` retires or moves each cited row; `GAPS.md` drops the note that its numbering is frozen for this target.
**Where**: `crates/piperine-cli/tests/docs.rs`
**Depends on**: T9
**Reuses**: findings.md §3.4 P1; Q13
**Requirement**: CC-12 (AC 2, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] `crates/piperine-cli/tests/docs.rs` is gone; the kept tests pass under `**Run suite**` with their names
- [x] Each removed test has a `retired.tsv` row naming the feature and check that cited it
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test: remove pins on the wording of tracking files`

---

### T11: Wording pins leave `spec_text.rs`

**What**: Remove from `crates/piperine-lang/tests/spec_text.rs` the tests that assert the wording of `docs/spec/*.md` (P2); keep the structural guards (every error code defined once, every method called in a fence is catalogued, the construct count, the file map) as the target `spec_structure`; `repoints/T11.tsv` retires or moves each cited row.
**Where**: `crates/piperine-lang/tests/spec_structure.rs`
**Depends on**: T10
**Reuses**: findings.md §3.4 P2
**Requirement**: CC-12 (AC 2, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] `spec_text.rs` is gone; `spec_structure` opens with a `//!` header and its tests keep their names
- [x] No remaining test asserts `contains(..)` on a sentence of the spec (reviewed in the commit body: the list of kept tests and why each is structural)
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(lang): keep the spec's structural guards, drop wording pins`

---

### T12: Uncited tests of the solver crates

**What**: For each `#[test]` of `piperine-solver`, `piperine-analog-solver` and `piperine-digital-solver` that no proof, task, inventory row or Book claim cites (126, findings.md §3.6): remove it when another test asserts the same rule on the same input (name the survivor in `worklists/duplicate_tests.tsv`), keep it otherwise with verdict `kept: <the rule it alone proves>`.
**Where**: `crates/piperine-repository-guards/worklists/duplicate_tests.tsv`
**Depends on**: T11
**Reuses**: findings.md §3.6
**Requirement**: CC-12 (AC 2)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] Every uncited test of the three crates has a verdict
- [x] No removed test was the only assertion of its rule (the commit body lists each removal with its survivor)
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(solver): remove uncited tests that duplicate another`

---

### T13: Uncited tests of the other crates

**What**: The same for the 207 uncited tests of lang, parity, api, transpile, root, interp, ir, cli, abi and plan.
**Where**: `crates/piperine-repository-guards/worklists/duplicate_tests.tsv`
**Depends on**: T12
**Reuses**: findings.md §3.6
**Requirement**: CC-12 (AC 2)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] Every uncited test of these crates has a verdict
- [x] The commit body lists each removal with its survivor
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test: remove uncited tests that duplicate another`

---

### T14: Test names defined in more than one target

**What**: Give each of the 57 names of findings.md Appendix E (140 definitions) a verdict: `removed` with a `replace` row in `repoints/T14.tsv` when two definitions assert the same thing, `kept: <what differs>` otherwise. The parity oracles and `tests/scenarios.rs` are `kept` (Q9).
**Where**: `crates/piperine-repository-guards/worklists/duplicate_tests.tsv`
**Depends on**: T13
**Reuses**: findings.md §3.3 T5, Appendix E
**Requirement**: CC-12 (AC 2, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] `every_duplicate_of_the_inventory_has_a_verdict` passes under `**Run worklists**` with no open row
- [x] `the_parity_oracles_are_not_reduced` passes under `**Run ledger**`
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test: one definition per duplicated test name`

---

### Phase 3 tasks: B4 Refusals have an owner

### T15: `Refusal`: one place words `P0001`

**What**: Add `Refusal`, `RefusedForm`, `RefusalRow`, `RefusalOwner` (design.md Components) with `RefusedForm` holding one variant, `Text`, that carries today's free text; `Checker::unsupported` and `Elaboration::unsupported` build a `Refusal` and report `Refusal::diagnostic()`; `ConstFault::Unsupported` becomes `ConstFault::Refused(Refusal)` and `elab/diagnose.rs` places it. No message changes.
**Where**: `crates/piperine-lang/src/refusal.rs`
**Depends on**: T8
**Reuses**: `elab/unlowered.rs`
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `p0001_is_worded_in_one_place` passes under `**Run refusals**`: the literal `"P0001"` is in one file of `src/`
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(lang): one owner words every unsupported form`

---

### T16: `P0001` no longer names a milestone

**What**: Change the label of `Refusal::diagnostic` from "… is outside the M1 subset" to "not supported yet" (Q12); `GAPS.md` §4.8 drops its row; the comments that say "the M1 subset" in `src/` say what the code does.
**Where**: `crates/piperine-lang/src/refusal.rs`
**Depends on**: T15
**Reuses**: spec Assumption 8
**Requirement**: CC-09, CC-10 (AC 4)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `p0001_does_not_name_a_milestone` passes under `**Run refusals**`
- [x] No non-test file says "M1 subset"
- [x] A test that pinned the old label is re-pinned exactly, named in the commit body
- [x] Gate check passes: Quick, and `cargo test -p piperine-cli -p piperine-api`

**Tests**: integration
**Gate**: quick

**Commit**: `fix(lang): drop the milestone name from the unsupported-form text`

---

### T17: The checker's refused forms are named

**What**: Each of the 98 refusal sites of `types/` raises a `RefusedForm` variant of its family in place of text; the row's `text` is the message's bytes.
**Where**: `crates/piperine-lang/src/types`
**Depends on**: T16
**Reuses**: T15
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `Refusal` of `types/` is built from `RefusedForm::Text`
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(types): name each refused form`

---

### T18: The value and function lowering's refused forms are named

**What**: The same for the refusal sites of `elab/` that lower values, patterns, aggregates, iterators, closures, methods and functions.
**Where**: `crates/piperine-lang/src/elab`
**Depends on**: T17
**Reuses**: T15
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `Refusal` raised by these files is built from `RefusedForm::Text` (the commit body lists the files)
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(elab): name the refused value forms`

---

### T19: The analog, digital and structure lowering's refused forms are named

**What**: The same for the remaining refusal sites of `elab/` outside `consts/`.
**Where**: `crates/piperine-lang/src/elab`
**Depends on**: T18
**Reuses**: T15
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No file of `elab/` outside `consts/` builds a `Refusal` from `RefusedForm::Text`
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(elab): name the refused hardware forms`

---

### T20: The constant evaluator's refused forms are named

**What**: The same for the 120 `ConstFault::Refused` sites of `elab/consts*`; `RefusedForm::Text` is deleted.
**Where**: `crates/piperine-lang/src/elab/consts`
**Depends on**: T19
**Reuses**: T15
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `RefusedForm` has no `Text` variant
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(elab): name the refused constant forms`

---

### T21: One method per repeated refusal

**What**: Each of the 25 messages raised from more than one site (68 sites, R3) is one named variant whose words live in one row of the refusal table, and each site builds that variant directly (coordinator decision, user AFK, pending review: the first attempt's one pass-through method per form, `refusal/repeated.rs`, was removed as indirection); the elaborator's copy of the two forms the checker refuses first (R4: `expect` with a non-literal message, a name as a pattern) becomes an internal guard `P0004`; `types/unsupported.rs` and `elab/unlowered.rs` fold into the table (R7).
**Where**: `crates/piperine-lang/src/refusal/forms.rs`
**Depends on**: T20
**Reuses**: findings.md §6 R3, R4, R7
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] A form's words are defined in exactly one row and each repeated form is one named variant, not one message per site: `each_form_words_live_in_one_row` passes under `**Run refusals**` (coordinator decision while the user is AFK, pending review: the per-form pass-through methods of the first attempt were removed as indirection)
- [x] `types/unsupported.rs` and `elab/unlowered.rs` are gone: `the_catch_all_refusal_files_are_gone` passes under `**Run refusals**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(lang): one method raises each repeated refusal`

---

### T22: The refusal table and its guard

**What**: Every `RefusedForm` has a `RefusalRow` with its owner: `Gap(id)` where a site already cites a `GAPS.md` row, `Unswept` otherwise; write `tests/support/unswept_count.txt`; `ROADMAP.md`'s `spec-closure` row gains "fills the refusal table (`refusal/forms.rs`), ends with no `Unswept`".
**Where**: `crates/piperine-lang/tests/refusals.rs`
**Depends on**: T21
**Reuses**: `tests/support/code_owners.tsv`
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `every_refused_form_has_a_row`, `every_gap_owner_names_a_gaps_row` and `the_unswept_count_only_shrinks` pass under `**Run refusals**`
- [x] `ROADMAP.md` hands the sweep to `spec-closure`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(lang): the refusal table has an owner per form`

---

### Phase 4 tasks: B3 Small defects of structure, back end

### T23: A circuit of devices always has its binding

**What**: Replace `CircuitInstance.abi: Option<Bound>` by the type that cannot be unbound (the empty circuit of `CircuitInstance::new` becomes its own constructor's type or holds an empty `Bound`), removing the 28 `.expect("a circuit of devices…")` (A2).
**Where**: `crates/piperine-solver/src/core/circuit.rs`
**Depends on**: T8
**Reuses**: findings.md §1.6 A2
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] No `expect` on the binding remains in `analyses/` or `core/circuit.rs`
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): a circuit of devices cannot be unbound`

**Notes**: one call changed in a test, because `CircuitInstance::from_netlist` (`pub(crate)`) now takes the binding: `sp.rs` `zero_ports_fails_loud` builds its empty circuit through `CircuitBuilder::new(..).build()`; its assertion is unchanged.

---

### T24: A NaN pole and an empty shoot are errors, not panics

**What**: `pz.rs:250` (`partial_cmp(..).unwrap()`) and `pss.rs:234,236,278,369` (`.last().unwrap()`) return the solver's `Error` with its `SolverDomain`.
**Where**: `crates/piperine-solver/src/analyses`
**Depends on**: T23
**Reuses**: findings.md §1.9
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] A test per site drives the input that panicked and reads the error (two new tests in the crate's analyses target: `a_matrix_with_an_infinite_entry_is_refused` in `pz.rs`, `a_result_with_no_step_has_no_final_step_error` in `tests/pss.rs` (the reader's claim: a shot always records its first step, so the shooting cannot be driven to it))
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `fix(solver): return an error for a NaN pole and an empty shoot`

---

### T25: The analog solver's invariants are types or errors

**What**: Each of the 23 `unwrap`/`expect` of `piperine-analog-solver` (`math/newton_raphson.rs`, `netlist.rs`, `tolerances.rs`, `device/{plan,assembly,flow,watch}.rs`) becomes the type that makes the case impossible, or the crate's `Error`.
**Where**: `crates/piperine-analog-solver/src`
**Depends on**: T24
**Reuses**: findings.md Appendix D
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `grep -rE 'unwrap\(\)|expect\(' crates/piperine-analog-solver/src` finds nothing outside `#[cfg(test)]`
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(analog-solver): no unwrap on a validated shape`

---

### T26: An `Ir` built by a host is refused, not panicked on

**What**: The 9 `panic!("…; check() refuses it")` of `piperine-plan`, the 2 of `piperine-transpile` and the 7 out-of-range panics of `ir/src/build.rs` return the crate's error; `ir::Checker::expect` is renamed (it reads as a panic and is not one).
**Where**: `crates/piperine-plan/src`
**Depends on**: T25
**Reuses**: findings.md §1.9
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] A test per crate builds the offending `Ir` through `IrBuilder` and reads the error: `an_own_terminal_on_a_branch_is_a_plan_error_not_a_panic` (`piperine-plan`, `tests/structure_shape.rs`), `a_probe_on_an_own_terminal_has_no_text_not_a_panic` (`piperine-transpile`, `print/analog.rs`) and `a_branch_on_an_own_terminal_is_labelled_not_a_panic` (`print/contribution.rs`); a checked `Ir` cannot reach those two print sites, so the tests hand the printer the terminal
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

- [ ] (6 of the 7 done in T55; the 7th, `IrBuilder::body_data`, is owned by T96 — coordinator decision, user AFK, pending review) the out-of-range panics of `ir/src/build.rs` return the builder's error

**Commit**: `fix(plan): refuse an unchecked ir with an error`

**Deferred (partly, to T55)**: the 7 out-of-range panics of `ir/src/build.rs` stay: `resolve_net`, `bind_nets`, `bind_reached_node`, `bind_reached_net` have 5 callers in `piperine-lang/src/elab/` (lane F's paths) and about 40 in tests; changing them to `Result` needs both. They are a builder-misuse panic (a handle of another builder), not a user-input path. Reported to the coordinator.

---

### T27: A trace sink replaces the debug prints

**What**: The `eprintln!` behind trace flags (`analog-solver/src/convergence.rs:543,569,625`, `solver/src/analyses/transient.rs:1756`) write to a `Trace` sink owned by `Policy` (A8); the unit test that greps its own source (`solver/src/analyses/tf.rs:455-500`, P4) leaves with a `retire` row.
**Where**: `crates/piperine-analog-solver/src/convergence.rs`
**Depends on**: T26
**Reuses**: findings.md §1.6 A8
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] No `eprintln!` in `src/` of the two crates; the trace a flag printed is the same bytes through the sink (one test: `a_trace_line_reaches_the_sink_with_the_bytes_the_flag_printed`)
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `refactor(solver): a trace sink owned by the policy`

---

### T28: `lib.rs` declares, it does not define

**What**: Move `Interpreter` and `Rejected` out of `crates/piperine-interp/src/lib.rs` (238 lines) and `Transpiler` out of `crates/piperine-transpile/src/lib.rs` (152) into modules named for them; each `lib.rs` keeps its doc, `mod` and `pub use` (A9).
**Where**: `crates/piperine-transpile/src/lib.rs`
**Depends on**: T27
**Reuses**: findings.md §1.6 A9
**Requirement**: CC-02
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] Both `lib.rs` hold no `struct`, `enum`, `impl` or `fn`; every public path is unchanged
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(transpile): lib.rs holds the map, modules hold the code`

---

### T29: One owner per rule written twice

**What**: The fatal-record rule lives in `piperine-api`'s `Verdict` and `cli/src/commands/run.rs:79` reads it; `Backend` is declared once (`piperine-api`) and `piperine-parity` uses it; the ground name is one `GroundName` of `piperine-solver` that `api/src/noise.rs:69` uses, and it accepts `gnd` only (S21, deferred to the user, see Deferred below: stop and report if a corpus, example or test uses `GND`, `vss` or `VSS` as ground). Adds `no_type_of_the_inventory_is_defined_in_two_crates` over the names of findings.md A4 and A6.
**Where**: `crates/piperine-api/src/verdict.rs`
**Depends on**: T28
**Reuses**: findings.md §1.6 A4, §2.2 S21
**Requirement**: CC-03
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `no_type_of_the_inventory_is_defined_in_two_crates` passes under `**Run boundaries**` (the rows T51 and T52 close are allowance rows)
- [x] Gate check passes: Quick, and `cargo test -p piperine-cli -p piperine-parity`

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(api): one owner for the verdict, backend and ground rules`

**Deferred**: S21 (the `GND`, `vss` and `VSS` aliases) is deferred to the user: the ground net's public label is `GND` (`core/net.rs`), so removing the alias changes host behaviour. `GroundName` accepts the four names again and `edge_gnd_name_routes_to_ground` keeps its original assertion. (Coordinator decision, user AFK, pending review.)

**S21 decided by the user, 2026-11-27**: "Sim... um gnd só!". The ground reference stays (the solver needs the circuit's zero) and is spelled `gnd` only: the ground net's printed label becomes `gnd`, and `GND`, `vss`, `VSS` stop naming ground and are refused with an error that names the one spelling (never silently a new node). Owned by T83.

---

### T30: Dead items leave; test-only items say whom they serve

**What**: Remove the 12 never-referenced `pub` items of findings.md §4.1; give each of the 78 test-only `pub` items of §4.2 that sits in the back-end crates a verdict in `worklists/test_only_items.tsv`: `kept: <the host it serves>` with a doc comment saying so, or `removed` with its test (a `retire` or `replace` row).
**Where**: `crates/piperine-repository-guards/worklists/test_only_items.tsv`
**Depends on**: T29
**Reuses**: findings.md §4.1, §4.2
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The 8 back-end items of the 12 are gone and the workspace builds
- [x] The other 4 (`round_integer`, `GenericParam::default_type`, `Ty::has_repr`, `DeferReason::InferredGenerics`) are removed by T51, T50, T49 and T48 (their Done-when lines)
- [x] Every back-end row of the worklist has a verdict
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `refactor: remove dead public items`

---

### T31: Recorded deviations are closed

**What**: For each of the 9 `SPEC_DEVIATION` comments (M5: `solver/src/analyses/adapters.rs:8`, `analog-solver/src/device/assembly.rs:222,393,415,477`, `solver/src/analyses/transient.rs:1433,1564`, and the two of `lang/src/pom` handed to T49): move the code to where the feature's design put it, or amend that design's text with the reason; delete the comment.
**Where**: `crates/piperine-solver/src/analyses/adapters.rs`
**Depends on**: T30
**Reuses**: findings.md §1.10 M5
**Requirement**: CC-02
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] No `SPEC_DEVIATION` in the back-end crates; each closure is named in the commit body with the design file it touched
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): close the recorded structure deviations`

---

### T32: A trait with one implementor earns its place or leaves

**What**: Give each of the 13 traits of findings.md A3 a verdict in `worklists/single_implementor_traits.tsv`: remove the linear-algebra layer over `faer` (`LinearSystem`, `SymbolicMatrix`, `SymbolicLinearSystem`, `FaerToNdarray`), `InitialValueApplyExt`, `Limbs`, `ElementSource`, `Factory`, `NetRead`, `StepperStrategy` and `HomotopyDriver` where the trait simplifies nothing; keep `DiscreteSide` (the protocol's seam) and the parser's `In` alias with the reason written on the trait.
**Where**: `crates/piperine-repository-guards/worklists/single_implementor_traits.tsv`
**Depends on**: T31
**Reuses**: findings.md §1.6 A3
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `every_single_implementor_trait_is_removed_or_justified` passes under `**Run worklists**`
- [x] no open row: `lang::In` (T43) and `numbers::Limbs` (T51) are closed by their Done-when lines
- [x] Gate check passes: Quick for abi, numbers, analog-solver and solver

**Tests**: integration
**Gate**: quick

**Commit**: `refactor: remove traits with one implementor and no use`

**Deferred**: rows `lang::In` and `numbers::Limbs` stay open until T43 and T51 (outside lane K's paths). `LinearSystem`, `SymbolicMatrix` and `SymbolicLinearSystem` are removed (fix round 1: `NewtonRaphsonSolver` has no backend parameter; its methods are inherent on `FaerSparseLinearSystem` and `FaerSymbolicMatrix`; test edits: the import at `tests/support/system.rs`, the `Solver` alias there, three ascriptions in `faer.rs`'s unit tests). `NetRead` is kept: `DiscreteSide` has an associated `Mark` and is not object safe.

---

### Phase 5 tasks: B2a Device fixtures and the back-end merges

### T33: `Device::react` has a default

**What**: Give `Device::react` the default body `Ok(Flow::Continue)` (A1, Q8); the `#[repr(C)]` contract and the thunks are unchanged.
**Where**: `crates/piperine-abi/src/device.rs`
**Depends on**: T14
**Reuses**: findings.md §1.6 A1
**Requirement**: CC-07
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] A test implements `Device` with `eval` only and its `react` thunk returns `Continue`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `feat(abi): a default react for a device with no reaction`

---

### T34: The device fixtures crate

**What**: Create the dev-only crate `piperine-device-fixtures`: the hand-written ABI devices as types whose methods are today's helpers, from `abi/tests/support/examples.rs`, `analog-solver/tests/support/devices.rs`, `digital-solver/tests/support/devices.rs`, `solver/tests/helpers/{abi_devices,abi_mixed,partials}.rs` and `solver/src/analyses/test_devices.rs` (M6: `R`, `C`, `L` become `Resistor`, `Capacitor`, `Inductor`), each device once, analog-only ones with no `react`. Adds `no_test_support_is_shared_by_path` and `no_allow_in_test_code` to `suite` (ratchets).
**Where**: `crates/piperine-device-fixtures/src/lib.rs`
**Depends on**: T33
**Reuses**: root `tests/` fixture types
**Requirement**: CC-12 (AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The crate builds with `#![deny(missing_docs)]`, no free function and one `PartialsCheck` over every device (`its_devices_pass_the_partials_verifier`, once)
- [x] `no_test_support_is_shared_by_path` and `no_allow_in_test_code` pass under `**Run suite**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test: hand-written devices as one fixtures crate`

---

### T35: `piperine-abi` tests: 11 targets become 2

**What**: Merge into `contract` and `thunks`, one `mod` per former target, on the fixtures crate; `repoints/T35.tsv`.
**Where**: `crates/piperine-abi/tests`
**Depends on**: T34
**Reuses**: T34
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 2 targets, each with a `//!` header; every test keeps its name; no `#[path]`, no `#[allow]`, no free helper
- [x] `no_crate_has_more_targets_than_its_plan` passes with the plan lowered to 2
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(abi): two targets on the device fixtures`

---

### T36: `piperine-analog-solver` tests: 13 targets become 3

**What**: Merge into `assembly`, `numerics`, `boundary` on the fixtures crate; `repoints/T36.tsv`.
**Where**: `crates/piperine-analog-solver/tests`
**Depends on**: T35
**Reuses**: T34
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 3 targets; every test keeps its name; `tests/support/devices.rs` is gone
- [x] Plan lowered to 3; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(analog-solver): three targets on the device fixtures`

---

### T37: `piperine-digital-solver` tests: 16 targets become 3

**What**: Merge into `engine`, `plan`, `boundary` on the fixtures crate; `repoints/T37.tsv`.
**Where**: `crates/piperine-digital-solver/tests`
**Depends on**: T36
**Reuses**: T34
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 3 targets; every test keeps its name; `tests/support/devices.rs` is gone
- [x] Plan lowered to 3; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(digital-solver): three targets on the device fixtures`

---

### T38: `piperine-solver` tests I: protocol, devices, analyses

**What**: Merge the `protocol_*` targets into `protocol`, the `abi_*` into `abi_devices`, and the small-signal and periodic ones (ac, noise, pz, pss, sens, adjoint, tf) into `analyses`, on the fixtures crate; the 27 copies of `its_devices_pass_the_partials_verifier` leave with `replace` rows to the one of T34; `repoints/T38.tsv`.
**Where**: `crates/piperine-solver/tests`
**Depends on**: T37
**Reuses**: T34
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The three targets pass with `--test-threads=1` and with the default
- [x] Every other test keeps its name; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(solver): protocol, device and analysis targets merged`

---

### T39: `piperine-solver` tests II: transient, host

**What**: Merge the transient targets (reentry, truncation, checkpoint, landing, jump, crossing, stepper) into `transient` and the host ones (`host_*`, `live_params`, `probe_selection`, session) into `host`; `parity_baseline` stays; `tests/helpers/` is gone; `repoints/T39.tsv`.
**Where**: `crates/piperine-solver/tests`
**Depends on**: T38
**Reuses**: T34
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 7 targets in the crate (`context_init` stays its own: its header requires a fresh process); both merged targets pass with `--test-threads=1` and with the default
- [x] Plan lowered to 7 (6 plus `context_init`); Gate check passes: Ledger
- Coordinator amendment (user AFK, pending review): the approved text said 6 targets; `context_init` needs a fresh process, so the target count is 7.

**Tests**: integration
**Gate**: ledger

**Commit**: `test(solver): transient and host targets merged`

---

### T40: The four back-end crates' tests are clean

**What**: Close the allowance rows of abi, analog-solver, digital-solver and solver for `no_free_helper_function_in_test_code`, `no_test_support_is_shared_by_path` and `no_allow_in_test_code`: a remaining helper becomes a method of a fixture type.
**Where**: `crates/piperine-repository-guards/allowances`
**Depends on**: T39
**Reuses**: T34
**Requirement**: CC-12 (AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The four crates have no row in the three allowances. Closed in fix round 1 of phase 5: the 36 `test_helper_functions` rows of `#[cfg(test)]` helpers in back-end `src/` (abi `raw.rs` 1, analog-solver 6, solver 29) are gone, each helper being a method of a `Cases` struct of its test module; solver's `analyses/test_devices.rs` now only places the fixtures crate's devices (coordinator decision, user AFK, pending review: lane T edited those `src/` helpers for this round, which breaks the circular wait with lane K)
- [x] Gate check passes: Quick for the four crates

**Tests**: integration
**Gate**: quick

**Commit**: `test: no free helper or path include in the solver crates`

---

### Phase 6 tasks: B6a Owners in `msl/`: lexer, printer, parser

### T41: `Lexer` and `NumberLiteral` own the lexer

**What**: The 27 free functions of `msl/lexer.rs` become methods of `Lexer` and `NumberLiteral` (`classify_number`, 96 lines, split by literal kind); the two `expect`s (`:310,619`) become total (F2, §1.9).
**Where**: `crates/piperine-lang/src/msl/lexer.rs`
**Depends on**: T22
**Reuses**: findings.md §1.2 F2
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The crate's row for the file leaves the free-function allowance; `long_functions.tsv` rows of the file have a verdict
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `lex` and `lex_bytes`, now `Lexer::lex` and `Lexer::lex_bytes`)
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(msl): the lexer's functions have an owner`

---

### T42: `Printer` owns the printer; `print.rs` splits

**What**: The 9 free functions of `msl/print.rs` become methods of `Printer`; the file (1 028 lines) splits into `print/{items,expressions,hardware}.rs` (F5).
**Where**: `crates/piperine-lang/src/msl/print.rs`
**Depends on**: T41
**Reuses**: findings.md §1.2 F5
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No free function in the printer; the formatter's output is byte-identical (the crate's `msl_*` tests, unedited but for the one exception: the calls of `print`, now `Printer::print`)
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(msl): the printer owns its helpers`

---

### T43: The parser's input, recovery and diagnostics have owners

**What**: The 57 free functions of `msl/parser/{entry,base}.rs` become methods of `TokenInput`, `Recovery`, `ParseDiagnostics` and the entry type `Parser`; the bookkeeping `unwrap`s (`entry.rs:388,557-560`) become total.
**Where**: `crates/piperine-lang/src/msl/parser`
**Depends on**: T42
**Reuses**: findings.md §1.2 F1; Q4
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The two files leave the free-function allowance; `piperine_lang`'s public parse entry points are unchanged
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `parse` and `parse_bytes`, now `SourceParser::parse` and `SourceParser::parse_bytes`)
- [x] the `lang::In` row of `worklists/single_implementor_traits.tsv` (`msl/parser/base.rs`, a trait alias) has a verdict: removed, or kept with its reason written on the trait (T32): kept, reason on the trait
- [x] Gate check passes: Quick

**Deferred**: the six fragment entry points stay free functions in `entry.rs` (6 rows of `free_functions.tsv`, kept, none added) because as methods of `SourceParser` the worklist guard lists them in `test_only_items.tsv` (a re-export line counted as their one product use) and that would add six rows. They are owned by the grammar tasks that follow: T44 `parse_expr` (closed by T44: `ExpressionGrammar::parse`), T45 `parse_type`/`parse_pat`/`parse_generics`, T46 `parse_module_item`/`parse_block` (done: `ModuleGrammar::parse`, `ExpressionGrammar::parse_block`). All six are gone; the first box is ticked. The entry type is `SourceParser`, not `Parser`: `chumsky::Parser` is the trait every grammar file names through `use super::*`, and a local `Parser` shadows it.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(parser): input, recovery and diagnostics have owners`

---

### T44: `ExpressionGrammar`

**What**: `msl/parser/expr.rs`: the 14 free functions become methods of `ExpressionGrammar`, a production being a method that returns its parser; `build` (430 lines) becomes one method per precedence level and form.
**Where**: `crates/piperine-lang/src/msl/parser/expr.rs`
**Depends on**: T43
**Reuses**: T43
**Requirement**: CC-04
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] The file leaves the free-function allowance; `build`'s row of `long_functions.tsv` is `split` (the rows of `build`, `block_like` and `stmt` are deleted: every method of `ExpressionGrammar` is under 60 lines, and the guard fails a row whose item is gone)
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `parse_expr`, now `ExpressionGrammar::parse`)
- [x] Gate check passes: Quick

**Closed from T43**: `parse_expr` is `ExpressionGrammar::parse` (its `free_functions` and `undeclared_words` rows deleted, none added). `parse` is a word product code spells on many lines, so the worklist guard does not list it in `test_only_items.tsv`.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(parser): the expression grammar is a type`

---

### T45: `TypeGrammar`, `PatternGrammar`, `ItemGrammar`

**What**: The 23 free functions of `msl/parser/{ty,pat,item}.rs` become methods of the three grammar types.
**Where**: `crates/piperine-lang/src/msl/parser`
**Depends on**: T44
**Reuses**: T44
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The three files leave the free-function allowance
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `parse_type`, `parse_pat` and `parse_generics`, now `TypeGrammar::parse`, `PatternGrammar::parse` and `GenericsGrammar::parse`)
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(parser): type, pattern and item grammars are types`

---

### T46: `ModuleGrammar` and `ParseCheck`

**What**: The 13 free functions of `msl/parser/msl.rs` become methods of `ModuleGrammar` and the 16 of `check.rs` methods of `ParseCheck`; `msl/diag.rs`'s free functions get their owner.
**Where**: `crates/piperine-lang/src/msl/parser`
**Depends on**: T45
**Reuses**: T44
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `crates/piperine-lang/src/msl` has no row in the free-function allowance
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `parse_module_item`, `parse_block` and `render`, now `ModuleGrammar::parse`, `ExpressionGrammar::parse_block` and `Diagnostic::render`)
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(parser): the module grammar and the parse check are types`

---

### Phase 7 tasks: B6a Owners in `pom/`, and the front end's small defects

### T47: `Classifier` owns classification

**What**: The 32 free functions of `pom/resolve/classify.rs` become methods of `Classifier`, which holds the `Ctx` they thread (F3).
**Where**: `crates/piperine-lang/src/pom/resolve/classify.rs`
**Depends on**: T46
**Reuses**: findings.md §1.2 F3
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The file leaves the free-function allowance
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(pom): the classification pass is a type`

---

### T48: Each resolution pass is a type

**What**: The passes whose entry is a free `run` (`pom/resolve/{mod,members,shape,leaves}.rs`) and the free functions of `scopes.rs` and `imports.rs` become `NameResolution`, `MemberResolution`, `ShapeCheck`, `LeafResolution` and methods of the scope and import types; `resolve/mod.rs` (167 lines) keeps declarations only and its hygiene exemption is deleted (M4).
**Where**: `crates/piperine-lang/src/pom/resolve`
**Depends on**: T47
**Reuses**: findings.md §1.2 F4
**Requirement**: CC-04, CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `pom/resolve` has no row in the free-function allowance and no hygiene exemption
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the hygiene registry entry of `resolve/mod.rs` in the guards' `suite_hygiene.rs`, removed with the exemption)
- [x] `DeferReason::InferredGenerics` (`lang/src/pom/resolution.rs`), never referenced (T30, findings 4.1), is removed
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(pom): each resolution pass is a type`

---

### T49: `BodyWalk`, and the rest of `pom/` has owners

**What**: `pom/body.rs:269-345` and `reflect/body.rs:621-660` become `BodyWalk`; the free functions of `pom/{index,to_ast,source,crates,design}.rs` and `pom/lower/mod.rs` get the owner of the data they read; `lower/mod.rs` (160 lines) keeps declarations only; the two `SPEC_DEVIATION` comments of `pom/{body,source}.rs` are closed as T31 does.
**Where**: `crates/piperine-lang/src/pom`
**Depends on**: T48
**Reuses**: findings.md §1.2 F4
**Requirement**: CC-04, CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `pom/` outside `builtin.rs` and `reflect/` has no row in the free-function allowance; no `SPEC_DEVIATION` in the crate
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `is_crate_name`, now `CrateGraph::is_crate_name`, in `lang/tests/pom_crates.rs`, `piperine-cli` and `piperine-project`; and the hygiene registry entry of `lower/mod.rs`)
- [x] `Ty::has_repr` (`lang/src/types/ty.rs`), never referenced (T30, findings 4.1), is removed
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(pom): walkers and lookups have owners`

---

### T50: Reflection: one file per handle family

**What**: `pom/reflect/mod.rs` (512 lines) keeps declarations only; `reflect/hardware.rs` (1 110 lines, 14 handles) splits into `module.rs`, `instance.rs`, `behavior.rs`, `nature.rs`; the free functions of `reflect/{mod,items,hardware,body}.rs` get owners; the last hygiene exemption is deleted. `docs/pom/` paths follow.
**Where**: `crates/piperine-lang/src/pom/reflect`
**Depends on**: T49
**Reuses**: findings.md §5, M4
**Requirement**: CC-02, CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No registered oversized `mod.rs`; every public path of `piperine_lang::pom` is unchanged
- [x] Verdicts in `test_only_items.tsv` for the POM's reflection items (kept: the public reflection surface `docs/pom/` documents)
- [x] `GenericParam::default_type` (`lang/src/pom/reflect/items.rs`), never referenced (T30, findings 4.1), is removed
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(pom): reflection handles one family per file`

---

### T51: `DynamicInteger` lives in `piperine-numbers`

**What**: Move `lang/src/elab/consts/integers.rs` (`DynamicInteger`, 50 methods) to `piperine-numbers`, documented under its `#![deny(missing_docs)]` (A6); the constant evaluator imports it.
**Where**: `crates/piperine-numbers/src`
**Depends on**: T50
**Reuses**: findings.md §1.6 A6
**Requirement**: CC-03
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The A6 row leaves the `boundaries` allowance; `crates/piperine-numbers/tests/purity.rs` passes
- [x] `BinaryFormat::round_integer` (`numbers/src/format.rs`), never referenced (T30, findings 4.1), is removed
- [x] the `numbers::Limbs` row of `worklists/single_implementor_traits.tsv` has a verdict: the trait is removed, or kept with its reason written on it (T32)
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(numbers): the dynamic integer belongs to the numbers crate`

---

### T52: One `LogicPattern`, one reading of an out-of-range float

**What**: `LogicPattern` is declared once (`piperine-lang`) and `api/src/logic_pattern.rs` is gone; the text of an out-of-range float is read by one type that `lang/src/elab/override_text.rs` and `api/src/param_text.rs` both use (A4).
**Where**: `crates/piperine-lang/src/types/logic_pattern.rs`
**Depends on**: T51
**Reuses**: findings.md §1.6 A4
**Requirement**: CC-03
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `no_type_of_the_inventory_is_defined_in_two_crates` passes with no allowance row
- [x] Gate check passes: Quick, and `cargo test -p piperine-api`

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(lang): one logic pattern and one float-text reader`

---

### Phase 8 tasks: B5a Owners in ir, plan, transpile, interp, project, api

### T53: `ir::Checker` becomes three checks

**What**: `ir/src/check.rs` (2 411 lines): `IdCheck` (dangling ids), `TypeCheck` (one method per `Expr` variant in place of the 518-line `expr`), `ClassCheck`, under `check/{ids,types,classes,statements}.rs` (G4).
**Where**: `crates/piperine-ir/src/check`
**Depends on**: T32
**Reuses**: findings.md §1.4 G4
**Requirement**: CC-05 (AC 2), CC-06
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] `Ir::check` reports the same errors in the same order (the crate's tests, unedited); the file's rows of `long_functions.tsv` have a verdict
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(ir): the check is three passes`

---

### T54: `ir::Printer` per section

**What**: `ir/src/print.rs` (1 626 lines) splits into `print/{body,expression,arenas}.rs`; `body` (241 lines) and `arenas` (130) become one method per section; the exhaustive `expr` table is `kept: one arm per variant` (G6).
**Where**: `crates/piperine-ir/src/print`
**Depends on**: T53
**Reuses**: findings.md §1.4 G6
**Requirement**: CC-06
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The printed IR is byte-identical (the crate's text tests, unedited)
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(ir): the printer has one file per section`

---

### T55: The IR model: one file per family

**What**: `ir/src/model.rs` (1 388 lines, 76 types) splits into `model/{body,analog,digital,value,function,types}.rs` along the comment banners the file already has; `model.rs` re-exports every path.
**Where**: `crates/piperine-ir/src/model`
**Depends on**: T54
**Reuses**: findings.md §5
**Requirement**: CC-02
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] Every `piperine_ir::model::…` path compiles unchanged across the workspace
- [x] `crates/piperine-ir/src/build.rs` holds no `panic!` on an out-of-range net, instance or slot: the 6 sites of `resolve_net`, `bind_nets`, `bind_reached_node` and `bind_reached_net` return the typed `BuildError`; the five call sites in `piperine-lang/src/elab/{place,resolvers}.rs` are **call-site changes only** (each reports `Elaboration::internal_error` with the error's text), and the test calls take `.unwrap()`
- [ ] (owned by T96, coordinator decision, user AFK, pending review: `DigitalLowering` moves most of the callers) the 7th site, `body_data` (`IrBuilder::body_data`, behind 22 builder methods such as `carrier`, `drive`, `event`): returning an error changes those 22 signatures and about 30 call sites in `piperine-lang/src/elab/{carriers,resolvers,body,children}.rs`, which is lane F's code, more than call-site edits; reported to the coordinator
- [x] The error path has a test: `build::tests::a_builder_call_with_an_id_it_never_handed_out_names_the_id_and_the_count` drives each of the four `BuildError` variants and reads its message (fix round 1, P8-5)
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(ir): the object model one family per file`

---

### T56: IR dependencies: the results apart from the walk

**What**: `ir/src/deps.rs` (1 320 lines): `Deps`, `BodyDeps`, `Sources` in their own files; `Walk::expr` (212 lines), `body` (144) and `finish` (110) split by form.
**Where**: `crates/piperine-ir/src/deps`
**Depends on**: T55
**Reuses**: findings.md §5
**Requirement**: CC-06
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate's dependency tests pass unedited; the file's rows of `long_functions.tsv` have a verdict
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(ir): dependency results apart from their walk`

---

### T57: `BodyPlanBuilder`; `plan/digital` by table

**What**: `BodyPlan::new` (292 lines) becomes `BodyPlanBuilder` with one method per table (terms, pins, sources, functions) (G10); `plan/src/digital.rs` (950 lines) splits into `digital/{carriers,records,reactions}.rs`.
**Where**: `crates/piperine-plan/src`
**Depends on**: T56
**Reuses**: findings.md §1.4 G10
**Requirement**: CC-06
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate's tests pass unedited; `BodyPlan::new`'s row is `split`
- [x] Gate check passes: Golden

- [x] `Digital::functions` verdict `split` (fix round 1, P8-2): one method per function family (`cross_functions`, `tolerance_functions`, `drive_functions`, `event_functions`, `delayed_functions`, `rearm_functions`) and `declare_function`; the row is gone because every part is under 60 lines

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(plan): a builder with one method per table`

---

### T58: `ValuePrinter` becomes three printers

**What**: `transpile/src/print/value.rs` (1 641 lines, 116 methods, 22 fields): `ExpressionPrinter`, `StatementPrinter`, `RecordPrinter`, each holding the fields it reads (G5); the unit tests of the file move with their printer.
**Where**: `crates/piperine-transpile/src/print`
**Depends on**: T57
**Reuses**: findings.md §1.4 G5
**Requirement**: CC-05 (AC 2)
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] The transpile goldens are byte-identical
- [x] Gate check passes: Golden
- [x] Test calls edited because a `pub` fn changed owner: `ValuePrinter::function` is `ExpressionPrinter::function` in `crates/piperine-transpile/tests/{aggregates,control,generics,number_widths}.rs` (the import and each call); the file's own unit tests moved with it to `print/expression.rs` (`use super::ExpressionPrinter`), and the two proofs of `ir-rust` that name them (C4, C67) and their rows in `uncited_tests.tsv` follow the module path

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(transpile): expression, statement and record printers`

---

### T59: The interpreter: `walk/` by statement family

**What**: `interp/src/walk.rs` (896 lines) splits by statement family; the crate doc says what the crate is (Q10: the reference for the analog core; it refuses every later form by name and gains no refusal test).
**Where**: `crates/piperine-interp/src/walk`
**Depends on**: T58
**Reuses**: findings.md §5; Q10
**Requirement**: CC-02
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate's tests pass unedited
- [x] `Walk::form_name` verdict `kept: one arm per variant, every arm a one-line name` (fix round 1, P8-2): all 60 arms are `Expr::X { .. } => "X"`
- [x] Gate check passes: Quick, and `cargo test -p piperine-cli --test twins`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(interp): the walk one file per statement family`

---

### T60: `piperine-project`: five owners

**What**: The 20 free functions of `project/src/*.rs` become methods of `Resolver`, `Lockfile`, `Version`, `GitCheckout` and `Project` (F12).
**Where**: `crates/piperine-project/src`
**Depends on**: T59
**Reuses**: findings.md §1.2 F12
**Requirement**: CC-04
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the free-function allowance; the cli's and api's calls follow in the same commit
- [x] `Walk::dependency` and `Walk::package` verdict `split` (fix round 1, P8-2): `dependency_source`, `apply_references` and `authors` are methods; both rows are gone
- [x] The fifth owner is `ProjectRoot`, not the design's `Project` (coordinator decision, pending review): `piperine-api` declares `Project` (`api/src/project.rs`) and `repeated_type_names` refuses a second type of that name; `ProjectRoot` holds the two F12 functions `find_root` and `load` (fix round 1, P8-4)
- [x] Gate check passes: Quick, and `cargo test -p piperine-cli`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(project): resolver, lockfile, version, checkout and project`

---

### T61: `Session`: one runner per analysis family

**What**: `api/src/session.rs` (1 087 lines): `Session::analysis` (179 lines) dispatches to one runner type per analysis family; opening (plan, transpile-or-interpret, bind) reads in the order of the data path (G8, M9).
**Where**: `crates/piperine-api/src/session`
**Depends on**: T60
**Reuses**: findings.md §1.4 G8
**Requirement**: CC-05 (AC 2), CC-08
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `Session`'s public methods are unchanged; the crate's tests pass unedited
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(api): one runner per analysis family behind the session`

---

### T62: The run request: one reader per key group

**What**: `api/src/request.rs` (1 271 lines) splits into `request/{run_table,overrides,options,grid}.rs`; `Keys::spec` (185 lines, 38 fields) becomes one reader per key group; the 6 free functions become methods of `Keys` (G9, F13).
**Where**: `crates/piperine-api/src/request`
**Depends on**: T61
**Reuses**: findings.md §1.4 G9
**Requirement**: CC-04, CC-06
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the free-function allowance; the request tests pass unedited
- [x] `Source::key` verdict `split` (fix round 1, P8-2): the table arms are `numbers` and `simparam_table`, the refusal of an unknown key is `unknown_key`; the function is 59 lines and its row is gone
- [x] Gate check passes: Quick, and `cargo test -p piperine-cli`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(api): the run request reads one key group at a time`

---

### Phase 9 tasks: B2b IR fixtures, one compile cache, more merges

### T63: The IR fixtures crate

**What**: Create the dev-only crate `piperine-ir-fixtures` from `ir/tests/support/{digital,devices}.rs` and `transpile/tests/support/mixed.rs`: the hand-built bodies as types (`Buck::dpwm`, 173 lines, one method per block).
**Where**: `crates/piperine-ir-fixtures/src/lib.rs`
**Depends on**: T40, T62
**Reuses**: T34's pattern
**Requirement**: CC-12 (AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The crate builds with `#![deny(missing_docs)]` and no free function; its bodies pass `Ir::check`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test: hand-built ir bodies as one fixtures crate`

---

### T64: ir, plan and interp tests merged

**What**: `piperine-ir` 15 → `model`, `text`; `piperine-plan` 9 → `shape`, `circuit`; `piperine-interp` 7 → `interpreter`, on the IR fixtures; the `#[cfg(test)] #[path]` include and its `#[allow(dead_code)]` in `interp/src/lib.rs` go; `repoints/T64.tsv`.
**Where**: `crates/piperine-ir/tests`
**Depends on**: T63
**Reuses**: T63
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 5 targets across the three crates; every test keeps its name
- [x] Plans lowered; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(ir): ir, plan and interpreter targets merged`

---

### T65: `piperine-transpile` tests: 29 targets become 5

**What**: Merge into `print`, `compile` (cache, rustc, load, compiled), `digital`, `analog`, `golden`, on the IR fixtures; the three `#[cfg(test)] #[path]` includes of `transpile/src/lib.rs` go; `repoints/T65.tsv`.
**Where**: `crates/piperine-transpile/tests`
**Depends on**: T64
**Reuses**: T63
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 5 targets; every test keeps its name; the goldens are untouched
- [x] Plan lowered to 5; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(transpile): five targets on the ir fixtures`

---

### T66: One compile cache per test run

**What**: `piperine-parity` gains `CompileCache::shared()`: one directory under the target directory for the whole run; the 32 `static CACHE: OnceLock<TempDir>` of api, cli, parity and the root use it. The task first proves the transpiler's cache is safe under two writers (a test with two processes) and adds the lock if it is not.
**Where**: `crates/piperine-parity/src/compile_cache.rs`
**Depends on**: T65
**Reuses**: findings.md §3.2
**Requirement**: CC-12 (AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] `grep -r 'static CACHE' crates tests` finds nothing; a run leaves no directory in `TMPDIR`
- [x] `two_processes_share_one_cache` passes in `piperine-parity`'s `harness` tests
- [x] Gate check passes: Quick for parity, api, cli and the root's `integrated`

**Tests**: integration
**Gate**: quick

**Commit**: `test(parity): one compile cache for a test run`

---

### T67: `piperine-api` tests: 27 targets become 5

**What**: Merge into `session`, `host`, `records`, `params`, `analyses`; shared helpers (`Bench::settings`, `Kept::record`, `Ignore::record`) are methods of one fixture type in `tests/support/`; `repoints/T67.tsv`.
**Where**: `crates/piperine-api/tests`
**Depends on**: T66
**Reuses**: findings.md §3.5
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 5 targets (the buck one stays `test = false`); every test keeps its name
  - Departure: 6 targets, `session`, `host`, `records`, `params`, `analyses` and `memory`. `memory` needs its own process because its counting `#[global_allocator]` measures the whole process: the two tests that measure take its turn (`Counting::alone`) and nothing else runs beside them. The shared sinks and settings are `piperine_parity::sinks::{Ignore, Kept}` and `CompileCache::settings`, not a support module of the crate. T67's commit subject says "five targets" for a commit that makes six.
- [x] Plan lowered; Gate check passes: Ledger
  - Departure: api went 26 to 6, not 5.

**Tests**: integration
**Gate**: ledger

**Commit**: `test(api): five targets and one fixture type`

---

### T68: cli, numbers and project tests merged

**What**: `piperine-cli` 10 → `commands`, `book`, `twins` (the two buck targets stay); `piperine-numbers` 8 → `integers`, `floats` with their optimised profile; `piperine-project` 5 → `project`; `repoints/T68.tsv`.
**Where**: `crates/piperine-cli/tests`
**Depends on**: T67
**Reuses**: findings.md §3.8
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 6 default targets across the three crates; every test keeps its name; `binary` and `shared_cache` exist once
  - Departure: they exist no more. A call is `PathBuf::from(env!("CARGO_BIN_EXE_piperine"))` or `CompileCache::shared().path()` (T66's one cache), so no copy of either is left. The cli has 3 targets (`commands`, `book`, `twins`), numbers 2, project 1.
- [x] Plans lowered; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(cli): cli, numbers and project targets merged`

---

### Phase 10 tasks: B6b `Checker` split, `types/` regrouped

### T69: `CheckState`: the checker's fields by concern

**What**: Partition the 68 fields of `Checker` into `ValueTables`, `PatternTables`, `ModuleTables`, `AnalogTables`, `CarrierTables`, `GenericsTables`, the existing `TraitTable` and the result `Types`, held by `CheckState`; `Checker` holds the state and the worklist. No method moves; every access goes through the table.
**Where**: `crates/piperine-lang/src/types/check.rs`
**Depends on**: T52
**Reuses**: design.md "Splitting `Checker`"
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] `Checker` has two fields; each table struct documents what it holds
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Golden
  - Note (P10-3): T69's What names a `PatternTables`; none exists. No field of the checker belongs to patterns alone (a pattern reads the value tables and the type tables), so `types/pattern/` has no table struct of its own (commit c0a1b5786).

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): the checker's state one table per concern`

---

### T70: `ExpressionTyping` and `types/value/`

**What**: Move the files design.md lists into `types/value/` and their methods from `impl Checker` to `impl ExpressionTyping`; `ValueTables`' fields become private to the directory.
**Decision (coordinator, user AFK, pending review)**: every typing view (`ExpressionTyping`, `PatternTyping`, `ModuleTyping`, `AnalogTyping`, `CarrierTyping`, `GenericsSolver`) borrows `&mut Checker`, not `&mut CheckState` as design.md's sketch says: `reach` and `check_ahead` use the worklist and re-enter `declaration()`, so a view must reach the worklist. The worklist stays in `Checker`, so "`Checker` has two fields" (T69, T76) stays true. A view is declared in its directory's `mod.rs` (the guard `an_inherent_impl_lives_with_its_type` accepts impls below the declaring `mod.rs`), derefs to `Checker` for what is no concern of its own (reporting, the worklist), and a call into another concern's method goes through `Checker`'s accessor (`self.expressions().check(..)`). A table's fields are private to its directory; another concern asks through a method of the table.
**Where**: `crates/piperine-lang/src/types/value`
**Depends on**: T69
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in `types/value/`; the diagnostics of every test are unchanged in text and order
  - Note: no test edited, and no call path of a moved `pub` item either: every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): expression typing owns its methods`

---

### T71: `PatternTyping` and `types/pattern/`

**What**: The same for `patterns.rs`, `aggregate_patterns.rs`, `cover.rs`, `logic_pattern.rs`.
**Where**: `crates/piperine-lang/src/types/pattern`
**Depends on**: T70
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in `types/pattern/`
  - Note: no test edited; every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): pattern typing owns its methods`

---

### T72: `GenericsSolver`, `TraitTable` and their directories

**What**: The same for `types/generics/` (generics, generic values, inference, substitution, obligations, bounds, module bounds, module generics) under `GenericsSolver`, and for `types/traits/` (traits, coherence, derives, repr) as methods of `TraitTable`.
**Decision (coordinator, user AFK, pending review)**: the methods of `types/traits/` report diagnostics and reach declarations, which a table of impls cannot do, so they are methods of a view, `TraitTyping`, declared in `traits/mod.rs` over the unchanged data type `ImplTable` (`CheckState::traits`); `traits.rs`, which declares `ImplTable`, becomes `traits/impl_table.rs`.
**Where**: `crates/piperine-lang/src/types/generics`
**Depends on**: T71
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in the two directories
  - Note: no test edited; every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): the generics solver and the trait table own their methods`

---

### T73: `ModuleTyping` and `types/module/`

**What**: The same for module, result, generation, templates, template items, param requirement, reach, bundle, bundle handles, handles and record.
**Where**: `crates/piperine-lang/src/types/module`
**Depends on**: T72
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in `types/module/`
  - Note: no test edited; every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): module typing owns its methods`

---

### T74: `AnalogTyping` and `types/analog/`

**What**: The same for analog, continuity, nature and nature rules.
**Where**: `crates/piperine-lang/src/types/analog`
**Depends on**: T73
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in `types/analog/`
  - Note: no test edited; every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): analog typing owns its methods`

---

### T75: `CarrierTyping` and `types/carrier/`

**What**: The same for carrier, definition, coverage, element target, event and reaction.
**Where**: `crates/piperine-lang/src/types/carrier`
**Depends on**: T74
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in `types/carrier/`
  - Note: no test edited; every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): carrier typing owns its methods`

---

### T76: `Checker` keeps the worklist

**What**: `types/table.rs` splits into `result_table.rs` (`Types`) and `callee.rs`; `model.rs` becomes `whole_model.rs`; `check.rs` holds the declaration worklist and the pass order; the allowance row of `Checker` in `an_inherent_impl_lives_with_its_type` is deleted; `types/`'s rows of `long_functions.tsv` have verdicts.
**Note (fix round 1, from verification P10-2)**: the first pass left `check.rs` carrying reporting, type lowering, signatures and the declaration passes. Round 1 moved them to their owners: reporting to the methods of `Diagnostics` (`Checker` keeps one-line forwarders of `report`, `coded`, `refuse`, `refuse_with`, and the three `mismatch*`, which need the design or `ModuleTyping`, plus `file_of_expr`: about 200 call sites ask `Checker` for them); type lowering, `function*`, `constant` and the signatures to `ExpressionTyping` (`value/lowering.rs`, `value/functions.rs`); `module`, `module_of`, `module_item`, `inside_generation` to `ModuleTyping` (`module/body.rs`). `check.rs` holds the worklist, the pass order, the accessors and those forwarders.
**Where**: `crates/piperine-lang/src/types/check.rs`
**Depends on**: T75
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-06
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `an_inherent_impl_lives_with_its_type` passes under `**Run ownership**` with no row for `Checker`
  - Note: the last row, `attributes.rs`, went when `AttributeCatalogue::misplaced` took over `check_attributes`.
- [x] `types/` holds 8 files at its root and 6 directories, as design.md's map
  - Note: the count in this box was a slip. design.md's map lists seven directories under `types/` (`value`, `pattern`, `module`, `analog`, `carrier`, `generics`, `traits`), and the root files are `attributes`, `callee`, `catalogue`, `check`, `mod`, `result_table`, `ty`, `whole_model`. The tree has seven.
- [x] Gate check passes: Golden
  - Note: also run, beyond the gate: `cargo test -p piperine-cli --test twins` and `cargo test -p piperine-parity`.

**Tests**: integration
**Gate**: golden

**Commit**: `refactor(types): the checker is its worklist`

---

### Phase 11 tasks: B5b Owners in abi, analog-solver, digital-solver, solver

### T77: `Validator` and `Thunk` own the ABI's functions

**What**: The 32 free functions of `abi/src/{validate,thunk,raw,verify,caller,layout,device,shape}.rs` become methods: `Validator` (holding the `Rule` list it reports; `cell_bytes`, 97 lines, split), `Thunk<D>`, and the type each remaining one reads; the 11 `extern "C"` functions stay (the exceptions of CC-04) and the allowance lists them by name (F11).
**Where**: `crates/piperine-abi/src`
**Depends on**: T40, T62
**Reuses**: findings.md §1.2 F11
**Requirement**: CC-04
**Lane**: K
**Executor**: Opus

**Done when**:

- [ ] The crate's free-function allowance holds exactly the 10 `extern "C"` functions of findings.md §1.2; `unsafe` is still only in `raw`, `thunk`, `caller`
  - Not met as written. 30 of the 32 rows are closed (`Validator`, `Thunk<T>`, `Verdict::of_partials`, `Shape::cell_lens`, `Layout::equals`, `Field::leaf_size`, `Pod::{from_bytes, from_bytes_mut, as_bytes}`, `Note::EMPTY`, `ShapeBuf::index`, `Handle::check_cells`). Two rows stay, `thunk.rs::module` and `thunk.rs::library`: generated code spells `use piperine_abi::thunk::{library, module};` and `module::<T>(..)`, so moving them changes the five transpile goldens by more than identifiers, which no row of design.md "What may move" allows (CC-09). The 10 `extern "C"` functions are not allowance rows: the guard permits them itself (`FreeFunctionPermit::ForeignAbi`), and a row for them would be stale. `unsafe` is still only in `raw`, `thunk`, `caller` (true).
  - Phase 11 fix round 1 (P11-4): the two rows are recorded as CC-04 exceptions in findings.md §1.2 (named, with the reason; owner: user review at T155 / device-abi-simplification). The goldens are not changed here; this box stays unticked until that review closes them.
  - Departure (P11-9): `Validator` holds the `Shape` it validates and returns the first `Rule` it finds broken, not the `Rule` list. The list is only the order of the checks, so a value that holds nothing but that order would own no state; the shape is what every check reads, which makes it the owner of the checks.
- [x] The fixtures crate and the transpiler's printed calls follow in the same commit; goldens byte-identical
  - Call-path edits of moved `pub` items (the one exception to "a refactor edits no test"): `validate(..)` → `Validator::validate(..)`, `layout_eq(..)` → `Layout::equals(..)`, `leaf_size(..)` → `Field::leaf_size(..)`, `cell_lens(shape, ..)` → `shape.cell_lens(..)`, `verify_partials(..)` → `Verdict::of_partials(..)`, `module_with(..)` → `Thunk::module_with(..)`, and their imports, in the tests of abi, analog-solver, digital-solver, solver, plan, transpile, interp, parity and root `tests/integrated/package.rs`, and in `device-fixtures/src/partials.rs`
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(abi): a validator and a thunk type own the free functions`

---

### T78: `abi/raw` by section of the contract

**What**: `abi/src/raw.rs` (1 138 lines, 27 `#[repr(C)]` types, 97 constants) splits into `raw/{views,shape,calls,constants}.rs` following abi.md's sections; `raw.rs` re-exports every path.
**Where**: `crates/piperine-abi/src/raw`
**Depends on**: T77
**Reuses**: findings.md §5
**Requirement**: CC-02
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] Every `piperine_abi::raw::…` path compiles unchanged; the layout tests pass unedited
  - Departure (P11-8): three tests changed, by file path and not by call path, because the split moves the text they read: `abi/tests/contract/contract.rs` (`ContractReading::raw_sources`, and the `raw` directory skipped by the no-`unsafe` scan), `transpile/tests/abi_source.rs` (a recursive `SourceTree` over `raw/`), `transpile/tests/cache.rs` (`raw.rs` → `raw/shape.rs`, including one assertion message). None is weaker: the pointer-field scan still reads all raw text, the `unsafe` scan still covers every non-raw file (`seen >= 6` holds), and the cache test still finds and replaces the `Field` struct.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(abi): the raw layout one file per contract section`

---

### T79: The analog capabilities own their stamping

**What**: The 28 free functions of `analog-solver/src/device/*.rs` become methods of `DdtStamp`, `FlowStamp`, `DelayStamp`, `LimitState`, `Watches` and `SmallSignal`, each holding the part of `Assembly` it reads; `stamp_validation.rs`, `crossing.rs` and `math/integration.rs` get their owners (F8).
**Where**: `crates/piperine-analog-solver/src/device`
**Depends on**: T78
**Reuses**: findings.md §1.2 F8
**Requirement**: CC-04
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the free-function allowance
- [x] Gate check passes: Quick, and `cargo test -p piperine-solver`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(analog-solver): each capability owns its stamps`

---

### T80: `AnalogPlan::bind_instance` by step

**What**: `bind_instance` (260 lines, `device/plan.rs:283`) becomes a method of `AnalogPlan` split by what it binds (terminals, branches, capability parts).
**Where**: `crates/piperine-analog-solver/src/device/plan.rs`
**Depends on**: T79
**Reuses**: findings.md §1.5
**Requirement**: CC-06
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] Its row of `long_functions.tsv` is `split`; the crate's rows all have verdicts
  - Departure: the row is deleted, not marked `split`: `bind_instance` is no longer long, and the guard refuses a row whose item is not. `Assembly::param_stamps` was split too and its row deleted. Phase 11 fix round 1 (P11-2): `NewtonRaphsonSolver::solve` and `solve_with_strategy` are split by verbatim extraction (`iterate`, `iterate_timed`, `seed_guess`, `exhausted_after`) and their rows are deleted; the crate has no row left.
- [x] Gate check passes: Quick, and `cargo test -p piperine-solver`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(analog-solver): binding an instance one step per method`

---

### T81: `ReactionRun` owns the digital execution

**What**: The 15 free functions of `digital-solver/src/run.rs` become methods of `ReactionRun`, which holds the engine parts the 8-to-10-parameter lists pass around; `#[allow(clippy::too_many_arguments)]` (`:764`) is deleted; `call_reaction` (148 lines) and `run_reactions` (123) split (F6).
**Where**: `crates/piperine-digital-solver/src/run.rs`
**Depends on**: T80
**Reuses**: findings.md §1.2 F6
**Requirement**: CC-04, CC-06
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] No free function and no `#[allow]` in the file; no function of it takes more than 5 parameters beyond `self`
  - Departure: two owners, not one. The D half (`write_net`, `write_element`, `fire_net`, `run_functions`, `run_cone`, `walk`, `call_function`, `apply`, `relax`) borrows the plan shared and the store mutably, the R half (`run_reactions`, `call_reaction`) the plan mutably and the store shared, and `Digital::shadow` has only `&self.plan`: one type holding both borrows cannot be built there. So `FunctionRun` (plan, store, dirty set, observer) owns D and `ReactionRun` (plan, snapshot, samples, ambient, instant, queue, observer, commit counter, settle commits) owns R. `fired_reactions` became `Firing::fired`, `cell_bytes` `CellReader::bytes` (with the `WHOLE`-read input loop the two calls duplicated, `CellReader::inputs`), `earliest_other` `LatestCalls::earliest_other`, `fault` `DigitalError::device_fault` (in `error.rs`). `call_reaction`'s commit closure became `CommitCheck` (`accept` → `plan_commit` → `statement` / `due` / `target`); `run_reactions` splits into `Job::list`, `call_all`, `cut_horizon`, `queue_commits`, `queue_commit`; `relax` into `RelaxGroup`, `relax_passes`, `hold_pass`.
  - Fix round 1 (P11-3, P11-6): `Digital::microsteps` is split (`resume_microstep`, `scan_nets`, `not_quiet`, `begin_microstep`, `live_at`, `suspended_for_host`, `analog_values`, `report`, `landing_after_functions`, with the private `Reached`) and its long-function row deleted; the fields of `ReactionRun`, `FunctionRun`, `CommitCheck` and `CellReader` carry `///`.
- [x] Gate check passes: Quick, and `cargo test -p piperine-solver`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(digital-solver): a reaction run owns the execution`

---

### T82: `DigitalPlan` and `Reachability`

**What**: The 12 free functions of `digital-solver/src/{plan,dag}.rs` become methods of `DigitalPlan` and `Reachability` (`analyze`, 102 lines, split) (F7).
**Where**: `crates/piperine-digital-solver/src/plan.rs`
**Depends on**: T81
**Reuses**: findings.md §1.2 F7
**Requirement**: CC-04
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the free-function allowance
  - Fix round 1 (P11-3): `Dag::build` is split (`refuse_cycles_outside_relax`, `group_steps`, `order_groups`) and its long-function row deleted.
- [x] Gate check passes: Quick, and `cargo test -p piperine-solver`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(digital-solver): the plan and its reachability are types`

---

### T83: `Bind::run` by pin role

**What**: `solver/src/core/bind.rs`: `bind` (371 lines) becomes `Bind::run` with one method per pin role (PORT, PARAM, GLOBAL, PRIVATE, the four the module doc names); the file's other 4 free functions get owners (F9).
**Where**: `crates/piperine-solver/src/core/bind.rs`
**Depends on**: T82
**Reuses**: findings.md §1.2 F9
**Requirement**: CC-04, CC-06
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] S21 (user, 2026-11-27): the ground is spelled `gnd` only. `GroundName` accepts `gnd`; the ground net's label (`core/net.rs`) prints `gnd`; `GND`, `vss` and `VSS` given as a node name are refused with an error naming `gnd`, in the builder and in a noise request (`api/src/noise.rs`); `edge_gnd_name_routes_to_ground` becomes a test of the refusal (a `replace` row)
  - `GroundName::refusal` words the one error. `CircuitBuilder::node` keeps returning a reference (its signature is unchanged) and records the refusal; `build` fails with it, so no circuit is ever built on such a node. The replace row is `repoints/T83.tsv` (`edge_a_ground_alias_is_refused`). `net.rs`'s `ground_is_a_pseudo_net_with_no_index` now asserts the label `gnd` (the S21 consequence). No example, Book listing, golden, fixture or spec page used `GND`, `vss` or `VSS` as ground; nothing printed moved.
  - Behaviour change, plainly (S21): the ground net's label is `gnd` where it was `GND` (`Net::ground().label()`, and `NodeIdentifier::Gnd` displays `gnd` too, fix round 1), and `GND`, `vss`, `VSS` no longer route to ground: the builder records a refusal that `build` raises. Fix round 1 (P11-1): a name is refused only when nothing in the design resolves under it. The builder only ever sees resolved full paths (`Top.vss`, never a bare `vss`), so a design's own `vss` never reaches the refusal; the noise request resolves the name first and refuses `GND`/`vss`/`VSS` (naming `gnd`) only when it resolves to nothing. Tests: `piperine-api/tests/noise.rs`, module `ground_spellings`: `a_node_named_like_a_ground_alias_is_an_output` (a design node `vss` is an output of a noise run) and `a_ground_alias_naming_nothing_is_e0801_naming_gnd` (`GND` naming nothing is `E0801` naming `gnd`).
- [x] No free function in the file; `bind`'s row is `split`
  - Departure: the row is deleted, not marked `split`: no method of the split is over the limit, and the guard refuses a row whose item is no longer long. `bind` is `Bind::run`; the pins bind through `continuous_pin` (PORT/PRIVATE, with `hold_and_tolerance`), `discrete_pin` → `discrete_port`, `parameter_pin`, `global_pin` (+ `global_net`), PRIVATE in `discrete_pin`; then `finish`, `mark_analog_reads`, `sample_numbers`, `InstanceBinding::into_plans`/`site_bindings`. The former per-instance `Bind` is `InstanceBinding`. The 4 other free functions: `encode` → `ParamValue::encode`, `bind_error` → `Bind::error`, `create` → inlined into `Bind::instance` (`Handle::create`), `analog_pins` → `InstanceBinding::analog_pins`.
- [x] Gate check passes: Quick, and `cargo test -p piperine-api`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): binding one method per pin role`

---

### T84: The analyses' helpers have owners

**What**: The 22 free functions of `solver/src/analyses/*.rs` and `solver/src/{core,protocol}/*.rs` (`solve_dense`, `dominant_monodromy_magnitude`, `restamp_jacobian`, `crossing_estimate`, the error builders) become methods of the solver type of their file (F10).
**Where**: `crates/piperine-solver/src/analyses`
**Depends on**: T83
**Reuses**: findings.md §1.2 F10
**Requirement**: CC-04
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the free-function allowance
  - Fix round 1 (P11-3): the long-function rows of this task's files are closed by splitting, each by verbatim extraction: `AdjointSolver::solve` (`transpose_solve`, `parameter_derivatives`), `NoiseSolver::solve` (`contributions`), `PssSolver::solve` (`starting_step`, `check_orbit_repeats`, `finite_difference_jacobian`, `update_jacobian`), `ParamStampCollector::diff_residual` (`tally`, `row_contributions`, with `StampPosition`) and `collect_device` (`requested_net`, `analytic_stamps`), `SpSolver::new` (`validate_ports`, `resolve_ports`), `Protocol::transient_loop` (`stop_tick`, `plan_step`, `attempt_step`, `run_step_instant`, `refuse_rejections`, `deliver_outcome`). No row of these remains.
- [x] Gate check passes: Quick, and `cargo test -p piperine-api`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): each analysis owns its numeric helpers`

---

### T85: `transient/` by responsibility

**What**: `solver/src/analyses/transient.rs` (2 012 lines, 17 types) splits into `transient/{options,system,step_control,scheduled_sets,attempt}.rs`; `TransientSolver::solve` (210 lines) reads as its stages (G7).
**Where**: `crates/piperine-solver/src/analyses/transient`
**Depends on**: T84
**Reuses**: findings.md §1.4 G7
**Requirement**: CC-02, CC-06
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] Every public path is unchanged; the transient and parity-baseline targets pass unedited
  - `transient.rs` stays the module root and re-exports every item at its old path (`Keep`, `Reentry`, `TransientAnalysisOptions`, `ScheduledSet`, `TransientSystem`, `UicClamp`; `DeviceRun`, `DeviceMark` crate-wide); it holds `TransientSolver`, its setup, recording and `solve`. `solve` reads as `reentry_point` → `scheduled_commits` → `check_reentry_binding` → `sides` → `run_protocol` (with `RunStart::enter` and `HostCommits::commit`) → `finish_solve`. `device_attempt` (110 lines) was re-keyed to `transient/attempt.rs`, and fix round 1 (P11-3) splits it (`refuse_exhausted_budget`, `target_time`) and deletes its row; `solve`'s row is deleted (no longer long). The allowance rows of the moved items are re-keyed to their new files with the same counts; the 11 undocumented rows of the file are deleted (the items are documented).
- [x] Gate check passes: Quick, and `cargo test -p piperine-api -p piperine-cli --test twins`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): the transient solver one file per responsibility`

---

### Phase 12 tasks: B11a The remaining merges

### T86: `piperine-lang` tests I: msl, pom, std

**What**: Merge the `msl_*` targets into `msl`, the `pom_*` into `pom`, the `std_*` into `std`; `design_of`, `diagnostics` and `snippet` exist once as methods of a `Checked` source fixture in `tests/support/`; `repoints/T86.tsv`.
**Where**: `crates/piperine-lang/tests`
**Depends on**: T68
**Reuses**: findings.md §3.8
**Requirement**: CC-12 (AC 3, AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] Every test keeps its name; the three targets open with a `//!` header
  - Annotation: `buck_example` (a hand-merged sibling with no target of its own in the design table) became the module `buck_example` of `pom`; `msl` holds 115 tests, `pom` 295 (with `buck_example`), `std` 71 = 481, the count of `#[test]` of the 20 former targets. `std/library.rs`'s two source-reading tests (`the_fixture_prelude_is_gone`, `no_pom_test_was_removed`) now walk the new directory layout; their assertions are unchanged.
- [x] Gate check passes: Ledger
  - Annotation: the `Checked` fixture's single `design_of`/`diagnostics`/`snippet` (the **What** line) belongs to the `types_*` files that define them (fourteen copies); it lands with T87, which merges those files, so the files are touched once.

**Tests**: integration
**Gate**: ledger

**Commit**: `test(lang): msl, pom and std targets merged`

---

### T87: `piperine-lang` tests II: types, elab

**What**: Merge the 30 `types_*` targets into `types_values`, `types_patterns`, `types_modules`, `types_analog`, `types_carriers`, `types_generics` (the directories of T70 to T75) and the 26 `elab_*` into `elab_values`, `elab_analog`, `elab_digital`, `elab_structure`, on the `Checked` and `Elaborated` fixtures; `repoints/T87.tsv`.
**Where**: `crates/piperine-lang/tests`
**Depends on**: T86
**Reuses**: T86
**Requirement**: CC-12 (AC 3, AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 15 targets in the crate (design.md's table); every test keeps its name
  - Annotation: the crate held 31 `types_*` and 27 `elab_*` targets, not the 30 and 26 of the text. `book` and `spec_codes` (named by no task) became modules of `spec_structure`, and `elab_buck` is the module `buck_converter` (its support module `buck` keeps the name). The plan counts them: msl, pom, std, six types, four elab, spec_structure, refusals = 15. Counts per target equal the `#[test]` count of their former files: types 88/56/72/69/80/88, elab 75/49/95/193, spec_structure 29.
- [x] Plan lowered to 15; Gate check passes: Ledger
  - Annotation: the one `Checked` fixture for `design_of`/`diagnostics`/`snippet` (T86's What) is not done here: the fourteen copies differ in signature (some return the source with the diagnostics, some take items and a body) and are free helpers of the files, so they close with T91 as methods of fixture types, together with every other helper.

**Tests**: integration
**Gate**: ledger

**Commit**: `test(lang): types and elab targets merged`

---

### T88: `piperine-parity` tests: 61 targets become 11

**What**: Merge the `source_*` targets by Part of the spec into `source_values`, `source_carriers`, `source_structure`, `source_behavior`, `source_execution`, `source_io`, `source_stdlib`, `source_host`; the twelve `parity_*` into `parity` (first check ngspice's per-twin caching survives one process; stop if a comparison would be skipped); `harness`, `boundary`; the 7 buck targets stay `test = false`; `repoints/T88.tsv`.
**Where**: `crates/piperine-parity/tests`
**Depends on**: T87
**Reuses**: findings.md §3.8
**Requirement**: CC-12 (AC 3, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 11 default targets; every test keeps its name; `the_parity_oracles_are_not_reduced` passes
  - Annotation: the 62 targets of the plan were 41 `source_*`, 12 `parity_*`, `harness`, `boundary`, `backend`, `backends`, `bench`, `deviation`, `project`, `run_errors` and `twins`. `backend`, `backends` and `deviation` became modules of `parity`; `bench` and `twins` of `harness`; `project` and `run_errors` of `boundary`. Per-target tests equal the former files' counts: source 114/84/115/69/39/29/55/9, parity 57, harness 20, boundary 11. Three tests needed a path edit that changes no assertion: `harness::two_processes_share_one_cache` starts its writers with the module-qualified `--exact harness::a_process_that_writes_the_cache`, and the corpus guard reads `tests/parity/*.rs` (leaving out the backend, backends and deviation modules, which the `parity_*` file filter never covered).
- [x] `cargo test -p piperine-parity --test parity -- --nocapture` compares every twin with ngspice
  - Annotation: ngspice is installed; the only `SKIP` lines are the six tests that pass `Lookup::Skip` or print the skip line on purpose (`uic_rc`, `tran_rc`, `diode_rs`, three noise twins). The per-twin comparisons are not cached across tests, so one process changes nothing: 56 of 57 passed on the first full run, the one failure being the corpus guard's file filter above.
- [x] Plan lowered to 11; Gate check passes: Ledger
  - Annotation: `root-e2e`'s C16 Run line `--test 'parity_*'` became `--test parity`; two proof-ledger rows that recorded the targets `parity` and `source_io` as missing were deleted because those targets now exist.

**Tests**: integration
**Gate**: ledger

**Commit**: `test(parity): source targets by spec part, one parity target`

---

### T89: The Book is one target

**What**: The 23 `book_*` targets of the root become the target `book` with one module per chapter (Q11); `inventory.tsv`'s `covered_by` cells and every feature's `Run` lines follow through `repoints/T89.tsv`; `CLAUDE.md` says "one module per Book chapter".
**Where**: `Cargo.toml`
**Depends on**: T88
**Reuses**: findings.md §3.8; Q11
**Requirement**: CC-12 (AC 3, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The root has 4 default targets (`book`, `integrated`, `scenarios`, `host_ii`) and the 2 buck ones
  - Annotation: `book` holds 355 tests, the sum of the 21 chapters and the two guards (`inventory_guard`, `claims_guard`) it replaces; `book_buck` and `buck_scenarios` stay `test = false`. The Book inventory resolver learned `piperine/<target>::<module>::<fn>` for a root target whose path is a `main.rs`. `ROOT_TARGET_EXEMPTIONS` is empty now: the root of `book` names `piperine::`, so the two guard exemptions went with the two guard targets.
- [x] `every_row_names_an_existing_test` and `every_block_of_the_book_has_one_row` pass under `**Run book**`
- [x] Gate check passes: Ledger
  - Annotation: five proof-ledger rows that recorded `book` as a missing target or test were deleted because the target exists now.

**Tests**: integration
**Gate**: ledger

**Commit**: `test: the book's chapters are modules of one target`

---

### T90: A design proven twice is proven from source

**What**: Remove the four tests of `transpile`'s `commits` module whose twins in `parity`'s `source_commits` module run by default (`replace` rows in `repoints/T90.tsv`); keep every hand-built test whose source twin is a buck target or that reaches an IR form the front end cannot write (verdict `kept` with the form); record `parity_*` and `tests/scenarios.rs` as both kept (Q9).
**Where**: `crates/piperine-repository-guards/worklists/duplicate_tests.tsv`
**Depends on**: T89
**Reuses**: findings.md §3.3 T2
**Requirement**: CC-12 (AC 2, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] Each removed test's proof rows name the source-level survivor
- [x] Gate check passes: Ledger
  - Annotation: the four tests (`two_commits_exchange_two_carriers`, `the_later_statement_wins`, `two_statements_make_a_pulse`, `an_unchanged_commit_fires_nothing`) were the whole of `transpile/tests/digital/commits.rs`, which went with them; their four worklist rows of `duplicate_tests.tsv` went because the names are no longer duplicated, and `ir-rust` C86 to C89 now run `piperine-parity --test source_execution` (`replace` rows of `repoints/T90.tsv`, applied by the tool). Kept with their verdicts: the hand-built twins whose source side is a buck target (`the_adc_commits_the_rounded_code_after_tconv` and the other rows still in the worklist) and `parity_*` (now the modules of `parity`) with `tests/scenarios.rs` as both kept (Q9, design.md).

**Tests**: integration
**Gate**: ledger

**Commit**: `test(transpile): drop commit tests the source run already proves`

---

### T91: No free helper, no path include, no `#[allow]` in any test

**What**: Close every remaining row of `no_free_helper_function_in_test_code`, `no_test_support_is_shared_by_path` and `no_allow_in_test_code` (lang, parity, transpile, api, cli, ir, plan, interp, root): each helper becomes a method of a fixture type (Q17).
**Where**: `crates/piperine-repository-guards/allowances`
**Depends on**: T90
**Reuses**: findings.md §3.5
**Requirement**: CC-12 (AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The three allowances are empty for every crate
- [x] `no_crate_has_more_targets_than_its_plan` passes with the plan at design.md's table (73; phases 14 and 17 add one target each, raising it to 75)
- [x] Gate check passes: Quick for the crates the task touched

> Progress (executor, Opus): every crate is converted and committed (`refactor(tests): <crate> helpers become fixture types (T91 part)`); the three allowances are now empty for every crate (goldens are excluded from the test-helper guard by name, design.md). Departures: design.md, "Departures of T91". The plan table's total gains the row of `piperine-lang-fixtures` (1).

**Tests**: integration
**Gate**: quick

**Commit**: `test: every test helper is a method of a fixture type`

---

### Phase 13 tasks: B6c `Elaboration` split, `elab/` regrouped

### T92: `ElaborationState`: the elaborator's fields by concern

**What**: Partition the 37 fields of `Elaboration` into `ValueTables`, `FunctionTables`, `AnalogSites`, `DigitalTables`, `StructureTables` held by `ElaborationState`, and the 42 fields of `Scope` into `ValueScope`, `AnalogScope`, `DigitalScope`. No method moves.
**Where**: `crates/piperine-lang/src/elab/elaborator.rs`
**Depends on**: T76
**Reuses**: design.md "Splitting `Elaboration`"
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] `Elaboration` holds the state only; `Scope` has three fields; each table documents what it holds
  - Note: the field-to-table partition, and how T93 to T97 use it (the views, the accessors, the visibility set for their `git mv`), is design.md's T92 annotation under "Splitting `Elaboration`".
  - Note: the value table is `ExpressionTables`, not `ValueTables`: `types/value/tables.rs` declares that name and `no_bare_type_name_is_declared_twice` refuses a second. `consts` and `impls` sit at the root of `ElaborationState` with `design`, `types`, `builder` (was `ir`), `locator`, `overrides` and `diagnostics`. The `Scope` flag `analog` is `in_analog_code`, since `scope.analog` now names the `AnalogScope`.
  - Note: the tables are not in `elaborator.rs` (the Where line) but in one file per concern at the `elab/` root (`value_state.rs`, `function_state.rs`, `analog_state.rs`, `digital_state.rs`, `structure_state.rs`), which T93 to T97 move as `<directory>/state.rs`; `elab/analog/` and `elab/functions/` cannot exist before `analog.rs` and `functions.rs` move.
  - Note: two in-source tests of `elaborator.rs` read the fields that moved: `elaboration.frames`, `.ir` and `.diagnostics` are `elaboration.state.structure.frames`, `.state.builder` and `.state.diagnostics`, and the test module imports `Frame` and `ValueType`, which the file no longer imports. No assertion changed.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): the elaborator's state one table per concern`

---

### T93: `ValueLowering` and `elab/value/`

**What**: Move the files design.md lists into `elab/value/` and their methods to `impl ValueLowering`; `lower.rs` becomes `expressions.rs` and `lower_expr_unchecked` (213 lines) one method per expression family.
**Where**: `crates/piperine-lang/src/elab/value`
**Depends on**: T92
**Reuses**: T92
**Requirement**: CC-05 (AC 2), CC-06
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Elaboration` in `elab/value/`; goldens, twins and the Book inventory are byte-identical
  - Note: `lower.rs` held `Scope` and the helpers every concern reads (`typed`, `typed_local`, `typed_written`, `value_type`, `type_of`, `expr_origin`, `emit`, `stmt`, `refuse_silent_failure`, `peel_parens`, `is_trait_function`, `is_generic_impl_item`, and the `Repr` width lookups `with_hand_written_widths`, `level_count`, `hand_written_width`, `hand_written_arguments`, `continuous`, `continuous_kind`): they stay `&self` methods of `Elaboration` and `Scope` stays beside it, all in `elaborator.rs` (design.md, T93 annotation). `lower_expr_unchecked` is 64 lines after `lower_folded_expression`, `lower_unary`, `lower_binary`, `lower_folded_if`, `lower_if`, `lower_field_expression`, `lower_method_expression`, `lower_numeric_method`, `lower_literal`, `lower_block_expression`, `lower_cast` and `lower_decided_match` took the arms; it keeps a verdict of `kept` (an exhaustive match over `ExprKind`).
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): value lowering owns its methods`

---

### T94: `FunctionLowering` and `elab/functions/`

**What**: The same for functions, variants, instances, handles and event functions.
**Where**: `crates/piperine-lang/src/elab/functions`
**Depends on**: T93
**Reuses**: T92
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Elaboration` in `elab/functions/`
  - Note: `functions.rs` is `functions/declarations.rs` (a module `functions/functions.rs` would repeat its directory) and `event_functions.rs` is `functions/events.rs`. Eight `&self` helpers that `Instance::name`, `is_inlined` and `instance_substitution` read from shared code stay on `Elaboration` in `elaborator.rs`: `impl_qualified_name`, `nature_target_name`, `trait_arguments_suffix`, `closure_owner_name`, `closure_ordinal`, `instance_substitution`, `callable_type`, `takes_handle` (design.md, T93 annotation).
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): function lowering owns its methods`

---

### T95: `AnalogLowering` and `elab/analog/`

**What**: The same for the 16 files of the analog block (contributions, selectors, `ddt`, `delay`, `noise`, `ddx`, expansion, symbolic, unroll, session, inflow, signal flow, node choice, nature, host sources).
**Where**: `crates/piperine-lang/src/elab/analog`
**Depends on**: T94
**Reuses**: T92
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Elaboration` in `elab/analog/`
  - Note: `analog.rs` is `analog/blocks.rs` (a module `analog/analog.rs` would repeat its directory). Seven read-only queries the shared `&self` code reaches stay on `Elaboration` in `elaborator.rs`: `assignment_reads`, `read_bindings`, `let_initializer`, `block_declaring`, `conditions_of`, `quantity_role`, `module_exprs`, `body_exprs`.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_behavior`
  - Note: no `source_behavior` target exists (merged into the `source_*` targets by an earlier phase); the analog `source_natures`, `source_derivative`, `source_delay`, `source_noise`, `source_partial`, `source_environment`, `source_limexp` and `source_reach` ran in its place, 8 targets, all green.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): analog lowering owns its methods`

---

### T96: `DigitalLowering` and `elab/digital/`

**What**: The same for the 14 files of carriers, elements, drives, loops, events, reactions, records and resolvers.
**Where**: `crates/piperine-lang/src/elab/digital`
**Depends on**: T95
**Reuses**: T92
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Elaboration` in `elab/digital/`
  - Note: `concrete_implementation` (read by `resolved_plans` from `&self`) stays on `Elaboration`, and `sub_scope` (the copy of a `Scope`) is `Scope::sub_scope` in `elaborator.rs`.
- [x] `IrBuilder::body_data` (`crates/piperine-ir/src/build.rs`) returns `Result<_, BuildError>` instead of panicking on an out-of-range body id, and the ~22 builder methods behind it and the elab callers (`carriers`, `resolvers`, `body`, `children`) propagate it as `Elaboration::internal_error`, the way T55 did for the other six sites (owner of T26's and T55's open box; coordinator decision, user AFK, pending review)
  - Note: done after the coordinator's decision of 2026-11-28 (user AFK, pending review).
  - Note: the 22 builder methods return `Result<_, BuildError>` (new variant `BodyOutOfRange`). The 27 callers in `elab/` report `P0004` through `Elaboration::built`; the call sites of test and fixture code (345: piperine-ir 113, piperine-plan 80, piperine-transpile 75, piperine-ir-fixtures 40, piperine-interp 34, piperine-parity 2, piperine-api 1) take `.expect("a body this builder handed out")`; no assertion, test name or behaviour changed.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_carriers`
  - Note: no `source_carriers` target exists; `source_carrier_arrays`, `source_events`, `source_commits`, `source_logic`, `source_aggregates`, `source_handles` and `source_implicit` ran in its place.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): digital lowering owns its methods`

---

### T97: `StructureLowering` and `elab/structure/`

**What**: The same for body, children, placement, bundles, generation, generic bodies, templates, structural params, hoisting, the three `reach` files and override text; the two `#[allow(clippy::too_many_arguments)]` of `generation.rs` become a parameter object.
**Where**: `crates/piperine-lang/src/elab/structure`
**Depends on**: T96
**Reuses**: T92
**Requirement**: CC-05 (AC 2), CC-06
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Elaboration` in `elab/structure/`; no `#[allow]` in `crates/piperine-lang/src`
  - Note: `place.rs` is `structure/placement.rs`; `reach/` moved whole to `structure/reach/`. The read-only queries that shared `&self` code reaches stay on `Elaboration` in `elaborator.rs`: `frame_bindings`, `implicit_ordinals`, `generation_loops`, `hoisted_callee`, `body_let_value`, `is_hoisted`, `is_value_input`, `placed_module`, `is_module_param`, `template_array_length`. The two `#[allow(clippy::too_many_arguments)]` became `GenerationRange` (`expand_range`) and `GeneratedLet` (`generated_let_level`); the guard row of `allow_attributes.tsv` is deleted.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_structure`
  - Note: no `source_structure` target exists; `source_modules`, `source_generation`, `source_generic_modules`, `source_nested_reach`, `source_reach`, `source_bundles` and `source_templates` ran in its place.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): structure lowering owns its methods`

---

### T98: `ConstEval` by value family

**What**: `elab/consts.rs` (1 073 lines) becomes `consts/evaluator.rs` holding the entry and the dispatch; each value family's methods live in its file of `consts/` (G3); `consts/composite.rs` (977 lines) splits by aggregate kind.
**Where**: `crates/piperine-lang/src/elab/consts`
**Depends on**: T97
**Reuses**: findings.md §1.4 G3
**Requirement**: CC-06
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `ConstEval` stays one type; every `impl ConstEval` is below `elab/consts/`
  - Note: `ConstEval` is declared in `consts/evaluator.rs` and every family file is below `consts/evaluator/` (the `impls_away_from_their_type` guard takes an `impl` as with its type when it is in the declaring file or below the directory that file opens, so the families sit under the file that declares the type, and `consts/mod.rs` stays a 35-line list). `evaluator.rs` holds the module doc, the struct, the constructor, the readers of its state and `fold`; `Bindings` is `consts/bindings.rs`, `ConstFault` and `Exit` `consts/faults.rs`. The methods that were in the 1 084-line file moved to the family files: `literal`, `real`, `boolean`, `unary`, `binary`, `known_binary`, `integer_binary`, `cast` to `numbers.rs`; `call`, `apply_function`, `instantiation_substitution` to `control.rs`; new `methods.rs` (`method`, `encoded_levels`, `known_method`) and `names.rs` (`path`, `body_let`, `body_let_value`, `is_trait_item`). `composite.rs` (978 lines) is 170 and the aggregate kinds have `aggregates.rs`, `comparison.rs`, `options.rs`, `patterns.rs`, `places.rs`, `sequences.rs`. `consts/imported.rs`, the only `impl Elaboration` of the directory, is `value/imported.rs` of `ValueLowering`; `bind_param`, `imported_tree`, `key_text` and `tree_text`, which `&self` code reads, stay on `Elaboration`. One test edited: `tests/elab_generics.rs::the_elaborator_reads_types_only_through_the_substitution` named the file `elab/consts.rs`; it names `elab/consts/` and `elab/consts/evaluator.rs` now, the assertions unchanged.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): the constant evaluator one file per value family`

---

### T99: `Elaboration` keeps the pass order

**What**: `elaborator.rs` holds `Elaborator`, `Elaboration::run` and the pass order; the allowance row of `Elaboration` is deleted; `elab/`'s rows of `long_functions.tsv` have verdicts.
**Where**: `crates/piperine-lang/src/elab/elaborator.rs`
**Depends on**: T98
**Reuses**: T92
**Requirement**: CC-05 (AC 2), CC-06
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `an_inherent_impl_lives_with_its_type` passes with no row for `Elaboration` or `ConstEval`
- [x] `elab/` holds 3 files at its root and 6 directories, as design.md's map
  - Departure (design.md, T99 annotation): `elab/` holds `elaborator.rs`, `mod.rs` and seven directories; `origin.rs` and `diagnose.rs` are below `elaborator/` with the shared helpers (`emitted.rs`, `typing.rs`, `naming.rs`, `queries.rs`, `imports.rs`), `Scope` and `ElaborationState`, so no `impl Elaboration` is away from its type. `elaborator.rs` is 291 lines. The 19 `long_functions` rows of `elab/` have verdicts: `lower_path` was split (`lower_param_path`, `lower_carrier_path`, `lower_binding_path`, 49 lines now) and its row deleted; `lower_option` lost its path, checked-arithmetic and `if` arms (209 to 128 lines); 18 rows are `kept` with a reason.
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `refactor(elab): the elaboration is its pass order`

---

### Phase 14 tasks: CC-11 ground: how the compiler finds a `std` item

### T100: Contract: what `std` can declare today

**What**: For each form design.md "What `std` must be able to write" lists (an inherent `impl` on a primitive type, `extern "intrinsic"` on a method and on a module, a trait with default type parameters, a generic method with an `Fn` bound, a trait bound satisfied by the compiler), write one acceptance test in the new target `std_declarations` that declares it in a `std`-like crate; record on the Handoff each form as *checks today* or *missing*, and for each missing one the task below that implements it as a general form. Also record §19 rule 11's exact set of field types and check each is a `Repr` type or `str` (what `RecordValue` is implemented for).
**Where**: `crates/piperine-lang/tests/std_declarations.rs`
**Depends on**: T91, T99
**Reuses**: findings.md §2.2, last paragraph
**Requirement**: CC-11 (AC 1)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] One test per form, passing or asserting today's refusal by its code, each named on the Handoff; the target plan of the crate rises by one, named in the commit body
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(lang): which declaration forms std can write today`

---

### T101: `LanguageItems`

**What**: Add `LanguageItem` and `LanguageItems` (design.md): each `std` item the compiler gives meaning to is found once, by its `std` path, at resolution. First users: the five intrinsics (`parse_table`, `parse_hex`, `matches_bits`, `logic`, `table_model`) and `Logic`, in place of `types/intrinsic.rs:30-40`'s `(namespace, name)` strings and the scan of `:123-130`.
**Where**: `crates/piperine-lang/src/pom/language_items.rs`
**Depends on**: T100
**Reuses**: `extern "intrinsic"` (§3 rule 10)
**Requirement**: CC-11 (AC 2)
**Lane**: single
**Executor**: Opus

**Done when**:

- [x] `a_shadowed_intrinsic_is_the_models_own_function` and `a_std_without_a_language_item_is_an_internal_error` pass in `std_declarations`
  - Note: a third test, `every_language_item_is_found_in_the_embedded_std`, proves each item's `std` path finds its declaration in the embedded `std` (a renamed or moved item fails it). `StdCrate` gained `with_namespace(name, text)` (a `std` namespace file beside the prelude). Departure (design.md, "LanguageItems: departure of T101"): `LanguageItems::of` finds the items a `std` declares and does not fail; `P0004` is reported where the compiler needs an absent item (`Checker::missing_language_item`), because the test designs build a `std` of a prelude alone and must stay clean. The refusal row "`logic` without the standard library's `Logic`" (`AnalogForm::LogicWithoutStandardLibraryLogic`, P0001) is that `P0004` now and left the table.
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `feat(lang): language items found by their std declaration`

---

### T102: The prelude-declaration guard, as a ratchet

**What**: Add to `std_declarations`: `every_builtin_is_declared_in_std` (allowance: today's `BUILTINS` rows outside the primitive list of S17), `no_std_item_is_found_by_its_spelling` (allowance: the string comparisons of findings.md §2.1, by file and count), `every_method_of_appendix_h_is_declared_in_std` (allowance: the 75 catalogue rows), `every_kept_special_case_has_its_written_reason` (S10, S17 to S20, each a doc comment in `std` naming the reason).
**Where**: `crates/piperine-lang/tests/std_declarations.rs`
**Depends on**: T101
**Reuses**: T6's `Allowance`
**Requirement**: CC-11 (AC 1, AC 2)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] The four tests pass under `**Run stddecl**`; each fails on a new builtin row, a new string comparison or a stale allowance row
  > Note: the mandated name `every_method_of_appendix_h_is_declared_in_std` is `every_method_of_the_appendix_catalogue_is_declared_in_std` in the tree, and the planted test is `a_missing_catalogue_declaration_is_found`: the single letter `h` is not a word the naming guard accepts, and a glossary row for it would clear unrelated names (P14-2).
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(lang): builtins must be declared in std`

---

### Phase 15 tasks: B7 Declare what exists I: traits, core, carriers

### T103: `std/traits.msl`

**What**: Declare `Repr` (with `WIDTH`, `encode`, `decode`), `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Default`, `Debug`, `Hash`, `From`, the six operator traits and `Resolve` as the spec prints them; the checker reads each signature from the declaration (`types/operators.rs:195-210`, `bounds.rs:266-376`, `generics.rs:163-172` lose their name tables); 19 `BUILTINS` rows leave; Appendix H.8 and H.10 say "declared in `std`" (S8).
**Where**: `crates/piperine-lang/std/traits.msl`
**Depends on**: T102
**Reuses**: T101
**Requirement**: CC-11 (AC 2, AC 3)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] The trait rows leave the guard's allowances; `#[derive]` and operator `impl`s of every corpus check as before
  - Note: the 16 `Trait` rows and the 3 `Member` rows left `BUILTINS` and `builtins_not_declared_in_std.tsv` (51 to 32); the spelling allowance fell from 290 comparisons in 68 files to 241 in 57. `piperine-lang` 1459 tests green, goldens, twins and the Book unchanged. Departures: design.md, "Departures of T103" (29 language items, not 19: the three `Repr` members and ten trait functions; `impl`s of a library trait follow §3.7; `Self` in a trait is the implementing type; the test `std`s gain the traits through `PomSource::with_traits` and `StdCrate::with_traits`; Part VII §22.7).
- [x] `docs/spec/index.md`'s revision note names S8
  - Note: `index.md` had no revision note: §0.11 "Revision notes" is new, its first row S8.
- [x] Gate check passes: Golden
  - Note: build 0 warnings (`--workspace --all-targets`); `piperine-lang` + `piperine-lang-fixtures` 1466/0; `piperine-repository-guards` 122/0; `piperine-transpile --test golden` 7/0; `piperine-cli --test twins` 6/0; `piperine --test book` 357/0; `piperine-cli --test book` 18/0 (the Book tests of `piperine-lang` are `spec_structure`, in its run); `piperine-parity` 653/0.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): the library traits are declared in the prelude`

---

### T104: The bounds of the text parsers are traits

**What**: `pub trait TableRow` and `pub trait Integer` in `std/io.msl` carry the contracts that are comments today (`parse_table<Row: TableRow, …>`, `parse_hex<T: Integer, …>`); `types/intrinsic.rs:56-95`'s hand typing goes (S15).
**Where**: `crates/piperine-lang/std/io.msl`
**Depends on**: T103
**Reuses**: T101
**Requirement**: CC-11 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] A wrong row type is refused by the bound, with the code it had; §22.6.4 prints the bounds
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Done**: `TableRow` and `Integer` are `LanguageItem`s and bounds the core satisfies (`BoundCheck::core_text_element`: `f64` or a non-empty tuple of `f64`; the integer types); `parsed_array` reads the bound from the function's declaration, still `E0180`, message reworded ("needs an array of `TableRow` elements"). Part VII §22.6.4 fences the traits, rule 7, Index row; index.md row S15; Book table row.

**Commit**: `feat(std): the text parsers state their bounds`

---

### T105: `std/core.msl`: the functions of §14 and the enum `Analysis`

**What**: Declare `now`, `temperature`, `simparam`, `analysis`, `is_static`, `freq`, `gmin`, `source_scale`, `potential`, `flow`, `ddx`, `ac_stim` as `extern "intrinsic"` functions with §14's parameters (the probe parameter a `Probe` bound, the second node a trailing `Option`, the position class by the declaring module), and `pub enum Analysis { Dc, Transient, Ac, Noise }`; the prelude re-exports the type, not its variants. `Analysis::Dc` and `is_static()` work; the bare names and `analysis(Static)` still resolve until T106. The function rows of `CORE_ROWS` and the `match name` of `elab/analog.rs:174-200` go (S11, S7).
**Where**: `crates/piperine-lang/std/core.msl`
**Depends on**: T104
**Reuses**: T101
**Requirement**: CC-11 (AC 2, AC 3)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] The 11 function rows and the `Analysis` type row leave the allowances; `analysis(Analysis::Dc)` and `is_static()` lower to what `analysis(Dc)` and `analysis(Static)` lower to (one model written both ways gives identical generated Rust)
  - Note: `builtins_not_declared_in_std.tsv` 32 to 20 rows (the 11 `Fn` rows and `Type Analysis`); `std_items_found_by_spelling.tsv` 241 comparisons in 57 files to 212 in 54. `an_analysis_kind_written_with_its_enum_lowers_as_the_bare_name` (`std_declarations`) elaborates one model written both ways (`analysis(Dc)` .. `analysis(Noise)`, `analysis(Static)` against `analysis(Analysis::Dc)` .. `is_static()`) and compares the printed IR, the text the generated Rust is printed from. Departures: design.md, "Departures of T105" (three class namespaces `std::core`, `std::core::solve`, `std::core::analog`; `Callee::CoreFunction`; `E0457` kept for the core function names until T109; an `Option` phase of `ac_stim` is `P0001` at lowering).
- [x] Part IV §14 says each primitive is declared in `std::core`; the revision note names S11
  - Note: §14 says each `fn` of its table is declared in `std::core` (the modules, `settle` and `bound_step` are T107's); Part VII gains §22.8 (three fences, a Sources row, six Index rows, twelve rows of the engine table); `index.md` §0.11 row S11.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_behavior`
  - Note: build 0 warnings (`--workspace --all-targets`); `piperine-lang` + `piperine-lang-fixtures` 1467/0; `piperine-repository-guards` 122/0; `piperine-transpile --test golden` 7/0; `piperine-cli --test twins` 6/0; `piperine --test book` 357/0; `piperine-cli --test book` 18/0; `piperine-parity` 653/0 (`source_behavior` 84/0 among them).

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): the core functions and the analysis enum are declared`

---

### T106: An analysis kind is written `Analysis::Dc`; `Static` is `is_static()`

**What**: Rewrite every bare `Dc`, `Transient`, `Ac`, `Noise` to `Analysis::Dc`, … and every `analysis(Static)` to `is_static()`: `std` (7 lines of `analog.msl` and `monitor.msl`), the `.msl` corpora (29 lines in all), the Rust test strings (60 lines), the spec (53 lines; §11.1 and §14.4 say the variants are written with their enum and `Static` is not an analysis) and the Book (3 lines, `inventory.tsv` fingerprints following); delete the five bare variant rows of `BUILTINS`, so a bare name no longer resolves (spec Assumption 16). A model that wants the short names imports them itself.
**Where**: `crates/piperine-lang/src/pom/builtin.rs`
**Depends on**: T105
**Reuses**: T105
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `an_analysis_kind_is_written_with_its_enum` passes under `**Run stddecl**`: `analysis(Dc)` is the ordinary unresolved-name error, `analysis(Analysis::Dc)` checks, and `use std::core::Analysis::*;` brings the bare names back in the file that writes it
  - Note: the test replaces T105's `an_analysis_kind_written_with_its_enum_lowers_as_the_bare_name` (a bare `Dc` no longer elaborates, so there is nothing to compare against): it checks the three spellings (`Analysis::Dc`, a bare `Dc` refused, `use std::core::Analysis::*;` then `Dc`) and that the imported and the written spelling print the same IR. `builtins_not_declared_in_std.tsv` 20 to 15 rows (`Variant` Dc, Transient, Ac, Noise, Static); `std_items_found_by_spelling.tsv` 212 comparisons in 54 files to 206 in 54 (`blocks.rs` 9 to 5, `analog.rs` 5 to 4, `continuity.rs` 2 to 1). `analysis_call`, `names_static`, `analysis_kind` read the declaration only; `analysis` is pure, a function that reads only it is not solve-reading (spec §3 table).
- [x] `grep -rnE 'analysis\((Dc|Transient|Ac|Noise|Static)\)'` over the tree finds nothing; twins, goldens and every parity source target are byte-identical
  - Note: the sources rewritten are `std` (`analog.msl`, `monitor.msl`), the `.msl` corpora, the Rust test strings, `docs/spec`, `docs/book/content.html`, `README`/`GAPS.md`; what is left by the grep is `.specs/` (history, not rewritten) and the printed IR of the intermediate representation, which keeps `analysis(Dc)`/`analysis(Static)` as its own text (`piperine-ir`, `piperine-interp` assertions of the printed form). Twins, goldens and the parity source targets pass unchanged.
- [x] The revision note names S7; `every_block_of_the_book_has_one_row` passes
  - Note: `index.md` §0.11 row S7; Part IV §11.1.1 and §14.4, Part VII §22.8 (rule 5 removed), `docs/pom/resolution.md`; one Book block changed (`modules#7`, its fingerprint in `tests/book/inventory.tsv`).
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity -p piperine-api`, `cargo test -p piperine --test book`
  - Note: build 0 warnings (`--workspace --all-targets`); `piperine-lang` all targets ok; `piperine-repository-guards` ok; `piperine-lang-fixtures` ok; `golden` 7/0; `twins` 6/0; `piperine --test book` 357/0; `piperine-cli --test book` 18/0; `piperine-parity`, `piperine-api`, `piperine-transpile`, `piperine-plan`, `piperine-ir`, `piperine-interp` ok.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): analysis kinds are written with their enum`

---

### T107: `std/core.msl`: the core modules, `settle`, `bound_step`

**What**: Declare `ddt`, `delay`, `limit`, `noise`, `cross`, `at` as `extern "intrinsic"` modules, the event `settle`, and `bound_step(dt: f64)` as an intrinsic function of the analog class; the parser's two peeks for `bound_step` (`parser/msl.rs:298`, `check.rs:378`) and `BuiltinKind::Statement` go (S11, S12).
**Where**: `crates/piperine-lang/std/core.msl`
**Depends on**: T106
**Reuses**: T105
**Requirement**: CC-11 (AC 2, AC 3)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The 8 rows leave the allowances; `E0404`'s cases are refused by the function-class rule with their code
  - Note: `builtins_not_declared_in_std.tsv` 15 to 7 rows (`Module` ddt, delay, limit, noise, cross, at; `Event` settle; `Statement` bound_step); `std_items_found_by_spelling.tsv` 206 comparisons in 54 files to 186 in 47. `bound_step` in a reaction or a `fn` is the class rule's `E0450` (`bound_step_out_of_analog_is_refused_by_its_class_e0450`, `types_analog`); in a module body any expression statement is `E0404` (`behavior_statements_in_a_module_body_are_e0404` keeps its row). The parse rows of `bound_step` (`E0121` in a `fn`, `E0404` in a reaction) left `msl/errors.rs`. `LanguageItem::PATHS` 57 to 66; the intrinsics 17 to 25; `std` namespaces 12 plus 3 nested (`core::structure` new); prelude re-exports 13 to 14. Renamed tests (repoint map `repoints/T107.tsv`): `builtin_instance_names_its_primitive` to `a_core_module_instance_names_its_std_declaration`, `an_extern_intrinsic_module_is_refused_p0001_where_it_is_used` (the T100 row above) to `an_extern_intrinsic_module_places_when_it_is_a_core_module`; the dangling ledger row of `msl-stdlib` C90 (T106) is repointed to `transient_is_the_kind_and_tran_the_module` and its `proof_ledger.tsv` row is gone.
  - Departure (user decision 2026-11-29): `settle` is `pub extern "intrinsic" fn settle() -> Event;`, written `on settle()`; every source, corpus, test string, Book listing and spec text moved, outputs unchanged; the bare `settle` as an `on` head is `E0430` (`a_bare_settle_is_a_function_and_no_event_e0430`, `types_analog`). The other decisions (the `{}` body form of an intrinsic module, `limit`'s `F: Fn(f64, f64) -> f64`, `CoreFunctionClass::Structure`, the general module-body `E0404`) are design.md "Decisions of T107".
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_behavior`

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): the core modules and bound_step are declared`

---

### T108: Carrier methods are declared; `rise` and `fall` compile from their source

**What**: `impl<T: Repr> Bit<T>` in `std/carriers.msl` declares `changed` and `prev`; `others` and `inflow` are declared on their bound; `Bit::rise` and `Bit::fall` compile from the bodies `std/values.msl:18-38` writes, and `Builtin::Rise`/`Fall`, `rise_guard`/`fall_guard` and the refusal of `types/call.rs:320` go (S13, S14). If `others` or `inflow` cannot be given by a bound, the task stops on that item and writes its reason in the allowance.
**Where**: `crates/piperine-lang/std/carriers.msl`
**Depends on**: T107
**Reuses**: T101
**Requirement**: CC-11 (AC 1, AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The 4 method rows leave the allowances or carry a written reason; a model's own `rise` on its nature runs
  - Note: S14 is done: `rise` and `fall` compile from the bodies of `std/values.msl` (inlined as any method returning `Event`); `Builtin::Rise`/`Fall`, `stdlib_builtin`, the six guard functions, `ValueForm::MethodDefinedByProjectCheckerKnowsOnly` and `AnalogForm::MethodOnBitItIsEdgeOf` are deleted; `a_model_may_write_its_own_rise_on_its_own_nature` (`elab_digital`). `std_items_found_by_spelling.tsv` 186 comparisons in 47 files to 182 in 47; `unswept_count.txt` 500 to 498. `Bit<u8>.rise()` is now `E0180` (the receiver does not fit `impl Bit`), where it was `P0001`.
  - Departure: S13 stops. `changed`, `prev`, `others` and `inflow` keep their four `BUILTINS` rows (`builtins_not_declared_in_std.tsv` stays at 7), with the reason written at the rows (`pom/builtin.rs`) and in design.md "Decisions of T108" 3: `extern "intrinsic"` on a method is `P0001` until T112, an `impl Bit<T>` would take `changed`/`prev` from every other nature, from params and from array elements, and no bound in the tree gives `others`/`inflow` to a resolved carrier or a node port.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_carriers`

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): carrier methods declared, rise and fall compiled`

---

### T109: One shadowing rule

**What**: A core name declared in `std` shadows like any prelude name; `E0457` narrows to `gnd`, `Nature` and `str` (`part_ii_carriers.md:438`, `part_iv_behavior.md:796`); `pom/builtin.rs:190` `is_core_primitive` goes (S16).
**Where**: `crates/piperine-lang/src/pom/builtin.rs`
**Depends on**: T108
**Reuses**: T105
**Requirement**: CC-11 (AC 3)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `a_model_may_declare_its_own_ddt` passes in `std_declarations`; the Book's `E0457` listing follows; the revision note names S16
  - Note: `Scopes::core_primitive_names`, the `!in_std` special case and `pom/builtin.rs::is_core_primitive` are gone; `E0457` is the three names `CORE_NAMES` of `pom/resolve/scopes.rs` (`gnd`, `Nature`, `str`) and every other item of a model shadows the library's by the one rule (§3.4.8, a model item over a glob import). Spec: Part IV §14 rule 1 and the `E0457` row, Part VII §22 rule 3, `docs/pom/resolution.md` (prose, error table, doctest). Book: the `E0457` row of the error table of chapter 13 writes `fn gnd() { … }` (was `fn ddt`), and says the core primitives of `std::core` can be replaced; the claim texts are unchanged, so the inventory ids are. Tests: `core_name_redefined_is_e0457` to `a_model_item_named_like_a_core_primitive_of_std_shadows_it` and `continuation_variable_redefined_is_e0457` to `a_continuation_variable_of_a_model_shadows_the_core_one` (`pom/resolve.rs`, repoint map `repoints/T109.tsv`); `e0457_a_core_name_cannot_be_redefined` and `a_name_of_yours_hides_the_library_but_not_the_core` (Book) now redefine `gnd`. `std_items_found_by_spelling.tsv` 182 comparisons in 47 files to 179 in 46; `LanguageItem::is_core_primitive`, test-only after this, is gone (its two test readers ask `is_core_function() || is_core_module()`); `free_functions.tsv` loses `is_core_primitive`.
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `feat(lang): core names shadow like any prelude name`

---

### Phase 16 tasks: B7 II with B8 (b), (c): `Range`, `Iterator`, `Option`, the method catalogue

### T110: `Range<T>` and `Iterator<T>` are named

**What**: `extern "intrinsic"` may mark a `struct` (§3 rule 10, Appendix B); `std/sequences.msl` declares `Range<T>` and `Iterator<T>`; `a..b` has type `Range<T>` and `iter()` returns `Iterator<T>`; H.9 loses the unnameable types; naming them gives no new position (S5).
**Where**: `crates/piperine-lang/std/sequences.msl`
**Depends on**: T109
**Reuses**: T101
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] `option_range_and_iterator_are_std_declarations` (its range and iterator halves) passes under `**Run stddecl**`
- [x] A struct expression of either type and a parameter of either type are refused by name
  - Note (departure, design.md "Decisions of T110" 2): the parameter, and every other position a model writes the type in, is `P0001` with the existing form of the rule a range or an iterator lives by ("a range/an iterator that is not ... written where it is used or bound by a `let`"); the struct expression is `E0186`.
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): ranges and iterators have named types`

---

### T111: `Option` is a `std` enum

**What**: `std/option.msl` declares `pub enum Option<T> { None, Some(T) }`; `?`, a left-out trailing parameter and the implicit `Some` name the declaration through `LanguageItems`, which maps it to the existing representation at one place; the 3 `BUILTINS` rows go; Appendix H.4 and §1 follow (S6). The IR does not change.
**Where**: `crates/piperine-lang/std/option.msl`
**Depends on**: T110
**Reuses**: T101
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] `option_range_and_iterator_are_std_declarations` passes whole; reflection lists `Option` as a `std` item
- [x] Transpile goldens and twins byte-identical
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): option is an enum of the library`

---

### T112: `std/numbers.msl`: the scalar methods

**What**: Declare the 32 methods of `f64`, the 13 of the integers (the signed-only rows under the `Int<N>` impl) and the 2 of `bool` as `extern "intrinsic"` methods; method lookup is the ordinary one and `IntrinsicBinding` maps each declaration to its `ir::Method` (S4).
**Where**: `crates/piperine-lang/std/numbers.msl`
**Depends on**: T111
**Reuses**: T101
**Requirement**: CC-11 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] 47 catalogue rows leave the allowance; `Lookup::Uncatalogued` for these receivers is the ordinary "no method" error with its code
  - Note (departures, design.md "Decisions of T112"): `extern "intrinsic"` on a method is the general form of §3 rule 10 (an intrinsic method with no language item stays `P0001` at its call); the 58 declarations (the 11 shared integer rows in both `impl<const N: usize> UInt<N>` and `Int<N>`) are language items of `ItemShape::Method`, found by `Crate::find` at `numbers::Type::method`; `IntrinsicBinding` sits in `types/callee.rs` beside `Method`, the row the elaborator already lowers; `then` and `then_some` are typed by their contract (`Method::is_typed_by_contract`), the 45 others from their signatures; `Float<N>` may name a const parameter (`Ty::GenericFloat`, §1 rule 5) so one `impl` serves the four float widths; the signatures write `Float<N>`/`UInt<N>`/`Int<N>` where Appendix H writes `Self` (the resolver gives `Self` of a family no width). Ratchets: Appendix H 75 to 28, spelling 149 in 34 files to 139 in 34, builtins 4.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_values`
  - Note: T108 stopped on four carrier methods and T112 owns closing them (coordinator decision, the user AFK, listed for review at T155): `changed`, `prev`, `others` and `inflow` stay `BUILTINS` rows until `extern "intrinsic"` on a method exists (this task). With it, T112 answers the two questions design.md "Decisions of T108" 3 leaves open (the `impl Bit<T>` that would take `changed`/`prev` from every other nature, from params and from array elements; a bound that gives `others`/`inflow` to a resolved carrier or a node port) and declares the four in `std/carriers.msl`; if no general bound exists, the rows are kept with a written reason and a user decision at T155, never left unowned.
  - Note (decision of T112, design.md "Decisions of T112" 7, for the user's review at T155): no general bound exists. A method is found by the type of its receiver's value; `changed`/`prev` belong to what the receiver is declared as (a carrier of any nature, a param, an element of an array of carriers; a local of the same type has neither), `inflow` to a node port, `others` to a resolved carrier, and no bound or `impl` of the language ranges over kinds of declaration. The four rows stay in `builtins_not_declared_in_std.tsv`, the reason written at the rows in `pom/builtin.rs`.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): scalar methods are declared in the library`

---

### T113: The methods of arrays, ranges, iterators and `Option`

**What**: Declare the 28 remaining rows of H.4 to H.7, the 14 typed from a payload or a closure as generic methods with an `Fn` bound (`map`, `filter`, `fold`, `any`, `all`, `zip`, `sum`, `then`, `and_then`, `unwrap_or_else`, …).
**Where**: `crates/piperine-lang/std/sequences.msl`
**Depends on**: T112
**Reuses**: T110, T111
**Requirement**: CC-11 (AC 2)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] `every_method_of_appendix_h_is_declared_in_std` passes with no allowance row
  - Note (departures, design.md "Decisions of T113"): the test is named `every_method_of_the_appendix_catalogue_is_declared_in_std` in the tree. The array methods are in `std/sequences.msl` beside the range and iterator methods (the design table put them in `numbers.msl`). Reversibility (H.7 rule 3) is not carried by a declared signature: `iter`, `enumerate` and `rev` join the 14 rows typed by their contract (17), the other 13 rows of H.4 to H.7 are typed from their signatures. Generic methods with an `Fn` bound are general (`a_generic_method_with_an_fn_bound_checks_and_elaborates`, checker and elaborator), the form the 12 closure rows are declared in. Ratchets: Appendix H 28 to 0, spelling 139 in 34 files to 111 in 33, builtins 4.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_values`

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): sequence and option methods are declared`

---

### T114: The hidden tables go

**What**: `types/catalogue.rs` is deleted; `BUILTINS` holds the closed primitive set of S17 and `gnd`, each with a doc comment in `std` saying where its rules are; `types::Method`'s name table and the remaining string comparisons go; the guards are strict.
**Where**: `crates/piperine-lang/src/pom/builtin.rs`
**Depends on**: T113
**Reuses**: T103 to T113
**Requirement**: CC-11 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `every_builtin_is_declared_in_std` and `no_std_item_is_found_by_its_spelling` pass under `**Run stddecl**` with empty allowances
  - Departure (T114): the box cannot fully close. The four carrier rows (`changed`, `prev`, `others`, `inflow`) stay `BUILTINS` rows by the recorded T112 decision (design.md "Decisions of T112" 7), so `builtins_not_declared_in_std.tsv` holds exactly those 4; the spelling allowance is not empty (97 comparisons in 30 files remain, most of them not item names: the lexer, the parser, the printer) and only what T114 names is deleted. Both go to the user's review at T155.
  - Fix round 1 of phase 16, the tests that prove it: P16-1 `self_in_a_generic_impl_is_the_type_the_impl_is_written_for`; P16-2 `expect_is_typed_from_its_declared_signature`, `expect_with_a_message_elaboration_cannot_read_is_p0001` (repointed from the checker's, `repoints/T113.tsv`), `a_row_with_an_fn_bound_admits_a_closure_a_functions_name_and_a_closure_variable` (the checker), `a_row_that_takes_an_fn_runs_a_functions_name_or_a_closure_variable_as_a_closure_literal` (the elaborator), `every_row_typed_by_its_contract_agrees_with_its_declared_signature`; P16-3 and P16-7 `every_builtin_row_is_found_by_its_role_and_no_role_is_on_two_rows`; P16-6 `a_carrier_method_on_a_local_value_is_e0161_like_rise`.
  - Fix round 1 (P16-3): the spelling allowance is re-measured at 47 comparisons in 22 files (the guard no longer measures `src/msl/`, and the primitive rows, `Default::default`, `Nature` and `Fn` are read by role or language item); the rest are path keywords, attribute names and the like, for T155.
  - Note: the empty-allowance box depends on T112 closing the four carrier rows (`changed`, `prev`, `others`, `inflow`) T108 kept; if T112 keeps any with a written reason, that row is the one this box cannot clear and the stop goes to the user's review at T155.
- [x] `the_revision_note_names_every_special_case_removed` passes under `**Run specstructure**` for S3 to S16
  - Note: the test reads §0.11 for S1 to S8, S11 (and its modules row), S12 and S14 to S16 (S9 is spec-closure's, S10 and S17 to S20 are kept, S13 stopped at the four carrier rows) and checks every link of each row names a page and a heading; two links to `#2264-parse_table-parse_hex` (S3, S15) named no heading and now name `#2264-include_str-parse_table-parse_hex`.
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `refactor(lang): the builtin tables are the library's declarations`

---

### Phase 17 tasks: B8 (a) Named variadic, `emit`, the reserved streams, `include_str`

### T115: A named variadic parameter parses

**What**: `fn_param` gains `'..' IDENT ':' type`; a call's arguments gain `'..' IDENT`, and a named argument `name: value` or a bare identifier may be a field (design.md's grammar; the spelling is §3.2.4's, spec Assumption 13); the POM carries both; §3.2 and Appendix B.3 are amended with design.md's text. Until T116 the checker refuses the forms by name.
**Where**: `crates/piperine-lang/src/msl/parser`
**Depends on**: T102
**Reuses**: design.md "Named variadic parameters"
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `a_named_variadic_parameter_and_its_arguments_parse_and_print` passes in the new target `named_variadics` (round trip through the printer); the target plan of the crate rises by one
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Departures (T115)**: the spec's existing §3.2.11 (a call through an `Fn` bound is positional only) and §3.2.12 (evaluation order) are renumbered §3.2.16 and §3.2.17 so the named-variadic rules keep design.md's numbers §3.2.11 to §3.2.15; their citations follow. The checker's refusals are two `P0001` forms owned by `GAPS.md` L98 (`code-clarity` T116): "a named variadic parameter" and "a forwarded named variadic argument" (the Unswept count stays 500). `E0140` is not raised for a named argument of a function that declares a named variadic (it is a field, §3.2.12), and `E0142` ignores `..name`. Guards: glossary term `variadic`, target plan `piperine-lang` 17, `docs/pom/mapping.md` row `argument`, two `uncited_tests.tsv` rows.

**Commit**: `feat(msl): a named variadic parameter and field arguments parse`

---

### T116: A named variadic is typed

**What**: `std/records.msl` declares `RecordValue` (no supertrait; the core implements it for the `Repr` types and `str`, spec Assumption 14) and `RecordFields`; the fields of a call form an anonymous record type; §3.2.11 to §3.2.13 and §3.2.15 hold for every `fn`: last parameter, at most one, bounded by `RecordFields`; a named argument that names no optional parameter is a field, and a name that is an optional parameter binds it; a bare identifier is `name: name`; distinct names (`E0604`); each field's type implements `RecordValue`; `..name` forwards. Two new codes take the next free numbers.
**Where**: `crates/piperine-lang/src/types/value`
**Depends on**: T115
**Reuses**: T115; spec Assumption 14
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] `a_user_function_declares_and_calls_a_named_variadic`, `a_named_variadic_must_be_last_and_bounded_by_record_fields`, `a_bare_identifier_is_a_field_of_its_own_name`, `an_optional_parameter_wins_over_a_field_of_its_name`, `a_repeated_field_is_refused` and `a_field_type_must_implement_record_value` pass under `**Run variadics**`
  > Note: T100's §19 rule 11 check found that `()` is `E0112` today with no `Repr` row (§2 table), so it is outside `RecordValue`'s `Repr` types and `str`: give `()` a `Repr` of width 0 or refuse it as a field (T100 Handoff).
- [x] Gate check passes: Quick

**Departures (T116)**: `()` is refused as a field (`E0606`), not given a `Repr`: `RecordValue` is exactly the `Repr` types and `str` (spec Assumption 14), and a width-0 `Repr` would add a row to §2 and a layout to the IR for a field that carries nothing; `emit!` keeps its own rule 11 until T118 amends it. The two codes are `E0144` (a named variadic not last, or not of a type parameter of its function bounded by `RecordFields`; a second one is not last) and `E0145` (an argument in the field position that is neither `name: value` nor an identifier, and, beyond design.md's text, `..name` of a name that is no named variadic, followed by another argument or passed to a function that declares none, and a read of a named variadic other than `..name`, which §3.2.15 allows nowhere else). A field's type is held to `RecordValue` with `E0606` and a repeated name is `E0604` at every such call (§19's codes, so `emit` keeps them at T118). The record type is `Ty::Record` (fields in order, and the type parameter of a forwarded named variadic, which an instantiation's substitution replaces by its fields). `std/records.msl` is the new namespace `std::records` (Part VII's sources table, Appendix G S4, the Book's `core-std` part and cheat sheet; `the_chapter_has_a_part_per_namespace` counts 11). Until T117 the elaborator refuses a call of such a function (`P0001` "a call of a function that declares a named variadic", `GAPS.md` L98, owner T117).

**Tests**: integration
**Gate**: quick

**Commit**: `feat(types): named variadic parameters for every function`

---

### T117: A named variadic runs

**What**: A function with a named variadic is instantiated once per record type (§3.2.14, MD-81) and `..name` forwards its fields.
**Where**: `crates/piperine-lang/src/elab/functions`
**Depends on**: T116
**Reuses**: T116
**Requirement**: CC-11 (AC 1)
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] `a_user_wrapper_forwards_its_fields` passes under `**Run variadics**` (elaboration) and `a_user_wrapper_over_emit_writes_the_record` in `source_io` (a run, after T118)
  > The `source_io` half lands with T118, which gives `emit` its declaration.
- [x] Gate check passes: Golden

**Departures (T117)**: a function with a named variadic is never an IR function: a record type is no IR value, so each call's instance (`Types::instantiation`, the record type folded under the caller's substitution) is inlined where the call stands, as an emitting function is (§19 rule 10), its fields bound once to locals named `function.variadic.field` (a `str` field to its text) and a forwarded named variadic to the fields it was bound to (`DigitalScope::records`). §3.2.14 gains a resolution saying so. A field written twice once forwarded fields are in is `E0604` at elaboration (the checker cannot see a forwarded record's fields). A recursion through such a function is `E0126`, as through a handle function. A left-out optional parameter is left unbound, as `bind_inlined_arguments` leaves one. `GAPS.md` L98 is closed. Guards: `forwards` joins the dictionary (the test name the task gives), and the `long_functions.tsv` row of `lower_emit` is deleted (its field lowering moved to `record_field_value`).

**Tests**: integration
**Gate**: golden

**Commit**: `feat(elab): a named variadic is instantiated per record type`

---

### T118: `emit` is a function of `std`

**What**: `pub extern "intrinsic" fn emit<F: RecordFields>(stream: str, ..fields: F);` in `std/records.msl`, found as `LanguageItem::Emit`; it lowers to the record the `emit!` form lowers to; `std/io.msl` calls it; §19's syntax, rule 11 and `E0602` are amended. `emit!` still parses.
**Where**: `crates/piperine-lang/std/records.msl`
**Depends on**: T117
**Reuses**: T117
**Requirement**: CC-11 (AC 1, AC 3, AC 4)
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] `emit_writes_the_records_it_wrote_before` passes under `**Run srcio**`: one model written both ways gives identical records and identical generated Rust
  > The two files (`tests/records/emit_bang.msl`, `emit_call.msl`) differ in their names and in one field's column, which only the source positions the generated comments name carry: the Rust is compared with the file name made one and the columns dropped; every other byte is identical.
- [x] Gate check passes: Golden

**Departures (T118)**: `emit` is the `std` function `pub extern "intrinsic" fn emit<F: RecordFields>(stream: str, ..fields: F)` in `std/records.msl` (`LanguageItem::Emit`, §22.9.2); the checker types a call of it as any named-variadic call and holds it to §19's site rules (`ModuleTyping::emit_call`, sharing `record_site` with `emit!`); the elaborator lowers it as `emit!` was (`lower_site`, shared), its stream the text of its first argument (`E0602` at elaboration otherwise) and its forwarded fields read from the locals the wrapper's call bound. Rule 11 is amended for both forms: a field's type implements `RecordValue` (`E0606`). **`RecordValue` widened (decision for the user's review):** a plain struct without `#[derive(Repr)]` was an `emit!` field before (`types_patterns` `composite_params_and_record_fields_type_check`), which T116's "the `Repr` types and `str`" would have refused, so by design.md's "stop if a type a record carries today is in neither group" and CC-09 the core also implements it for a struct, tuple, array or `Option` whose leaves are those types (the former rule 11 set, `is_plain_composite`), `()` alone excepted; `std/records.msl`, §22.7.1 and the Book say so; the T100 test `section_19_rule_11_field_types_are_repr_types_or_str` now writes a value of each kind in a reaction, both forms, and expects `E0606` for `()` only (it was vacuous: its `note` was never reached). The streams a function writes are `WrittenStream` (`Named`, or `Given` for an `emit` whose stream is a `str` parameter), `Types::emits` returning them; `types_analog/events.rs` reads them so. `E0603` for a `Given` stream that is `sim` or `checks` in `analog` is not checked at elaboration (T119's `ReservedStream` owns it). `repr_ok` lost its last use and is deleted. The Book's `core-std` part and engine table name `emit` (six engine items); Part VII §22.6's fences follow `std/io.msl`.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): emit is an ordinary function with a named variadic`

---

### T119: `finish` and `check` write the reserved streams

**What**: `std/io.msl` declares the intrinsics `finish(failed, msg)` and `check(kind, name, pass, margin)`; `fatal`, `require`, `cover`, `target` call them; the reserved-field table (`types/record.rs:44-55`) goes; the backends find the two streams by declaration through one `ReservedStream` of `piperine-ir` (A5); an `emit` to `sim` or `checks` is `E0603` (S2).
**Where**: `crates/piperine-lang/std/io.msl`
**Depends on**: T118
**Reuses**: T118
**Requirement**: CC-11 (AC 1, AC 3, AC 4)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `finish_and_check_are_the_writers_of_the_reserved_streams` passes under `**Run srcio**`; the texts `"sim"` and `"checks"` are in one file of `piperine-ir`
  > The second half is `the_texts_of_the_reserved_streams_are_in_one_file` (same target): it reads every `crates/*/src` file but the repository guards' up to its `#[cfg(test)]`.
- [x] Twins byte-identical
- [x] Gate check passes: Golden, and `cargo test -p piperine-api -p piperine-cli`

**Departures (T119)**: `finish(failed: Option<bool>, msg: Option<str>)` and `check(kind, name, pass: Option<bool>, margin: Option<f64>)` are `extern "intrinsic"` functions of `std/io.msl` (`LanguageItem::Finish`/`Check`, `LanguageItem::reserved_stream`), lowered by the elaborator as one site of `sim` or `checks` (`lower_reserved_call`): the arguments in parameter order, a parameter left out writing no field, `finish` also writing `finish: true` (`SiteField::Raised`). The reserved-field table and `is_reserved` are deleted; the field types are the parameters'. `ReservedStream` (`piperine-ir/src/reserved.rs`) spells the two names once; `api` (`record.rs`, `verdict.rs`), `parity` (`scenario/run.rs`) and `transpile` (`print/record.rs`) read it (`cli` has only test text). `emit` to `sim` or `checks` is `E0603` at the checker (a literal stream, either form) and at elaboration (a `Given` stream). Sites that wrote a reserved stream directly: `tests/fixes/finish.msl` `Idle` (two `emit!("sim", finish = false)`) — inexpressible now (`finish` always writes `finish: true`), so the two lines are gone and `IdleBench` still proves a run with no `finish` reaches its end; the lang fixtures `reads.msl`, `unreadable.msl`, `not_utf8.msl` and three Rust test strings now write the stream `notes`; `types_analog` `a_field_type_conflict_is_e0605` lost its three reserved-field rows (the table is gone) and gained `an_emit_to_a_reserved_stream_is_e0603`; `Book` `core_std` row `E0605 emit!("checks", name = 3)` is now `E0603` (its claim row `core-std~64ee891d` and test are replaced by `e0603_an_emit_to_a_reserved_stream_is_refused`). `std/io.msl` order is `finish`, `fatal`, `check`, `require`.. so Part VII's fences stay contiguous; the engine table and the Book's engine part count eight items. Goldens: none changed. Ratchet rows deleted: `std_items_found_by_spelling` (`types/module/record.rs`), `free_functions` and `undocumented_items` (`is_reserved`, `reserved_field`), and the `proof_ledger.tsv` row of this test.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): finish and check own the reserved streams`

---

### T120: The corpora call `emit`

**What**: Rewrite `emit!("s", a = b)` to `emit("s", a: b)` in the 65 `.msl` files (examples, twins' sources, parity models, e2e fixtures) and in the Rust test strings of every crate: the `!` goes and each field's `=` becomes `:`, found by the old production's spans, never by a textual replace, so no `=` inside a value is touched; a site that wrote `sim` or `checks` directly becomes `finish(..)` or `check(..)`, each listed in the commit body.
**Where**: `crates/piperine-parity/tests`
**Depends on**: T119
**Reuses**: T118, T119
**Requirement**: CC-11 (AC 3, AC 4)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `grep -rn 'emit!' --include=*.msl .` and the same over `crates/*/tests tests` find nothing but the parse-error tests of T122
  > Left for T121/T122 with their owners: `examples/rc/benches/step.msl` (the Book shows it file for file, so it moves with the Book's block), `tests/book/**` and `crates/piperine-cli/tests/book.rs` (they read the Book's text), `tests/msl/{parser,errors}.rs`, `pom/body.rs` and `std_declarations.rs`/`spec_structure/book.rs` (they test the production or the Book), the pair `records/emit_bang.msl`/`emit_call.msl` and `source_io/records.rs`'s comment (T118's equivalence proof).
- [x] No golden, twin output or expected record changes
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity -p piperine-api -p piperine-cli -p piperine --test integrated`

**Departures (T120)**: the rewrite is a script over the old production's argument lists (a field is the identifier at nesting level one after a comma and its `=`; strings, `\"` and `//` skipped), run over 104 files (about 420 sites; no site wrote `sim` or `checks`, T119 having done those). Prose mentions in comments of the rewritten tests follow. Tests that checked a source over an *empty* standard library cannot call `emit` (a `std` function): `types_patterns` `a_closure_called_outside_its_class_is_e0122`, `types_values` `a_named_emitting_fn_where_emit_is_not_allowed_is_e0122` and `str_is_a_value_type_in_every_position` now check over `std`. Two expectations moved with the form: the E0604/E0605 snippets of `types_analog/events.rs` are the field as written (`a: 2.0`) and the value (`true`), and an `Event` written as a field in a reaction is read as a `bool` like any call argument (§13), so the 'an event is not a value' clause of `a_repeated_or_reserved_field_is_e0604` is gone.

**Tests**: integration
**Gate**: golden

**Commit**: `refactor: models and tests call emit as a function`

---

### T121: The Book and the spec's lists call `emit`

**What**: Rewrite the 98 Book lines (`emit("s", a: b)`) and the remaining spec mentions (`index.md:27,175`, Appendix B's tables and counts, Appendix C `:49,60`, Appendix G `:37`, Part VII §22.6); `tests/book/inventory.tsv` takes the new fingerprints; the Book's prose on "the one output statement" says "function".
**Where**: `docs/book/content.html`
**Depends on**: T120
**Reuses**: T120
**Requirement**: CC-11 (AC 3)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `every_block_of_the_book_has_one_row` and `every_row_names_an_existing_test` pass under `**Run book**`; no Book listing changes verdict
- [x] `the_revision_note_names_every_special_case_removed` passes for S1 and S2
  > Unticked by phase 17 verification (P17-7), re-ticked by T114: the test now exists (`spec_structure`, `structure.rs`) and passes for S1 and S2.
  > The test and the note's format are T114's (lane F) and do not exist on this branch yet: `docs/spec/index.md` §0.11 names S1 and S2 in a table (Id, special case, removed by, now), for T114 to adopt or reshape at the merge.
- [x] Gate check passes: Golden, and `cargo test -p piperine --test book`

**Departures (T121)**: besides the 107 Book lines and the spec's lists, T119 and T120's leftovers moved here: `examples/rc/benches/step.msl` with the two Book blocks that show it, the whole of `tests/book/**`, `crates/piperine-cli/tests/book.rs` and `spec_structure/book.rs`. Three Book rows changed code because the form did: `emit(\"hello\");` in a module body is no item (`E0900`; the `E0601` row is now `let x = emit(\"hello\");`), a stream that is not a string is `E0180` (was `E0602` with `emit!`), and a format-string field is `E0145`; `E0603` took the row of `emit(\"checks\", name: 3);`. 15 claim rows moved to the ids of their rewritten sentences, three were added or recoded (`values~bc5b0266`, `errors~39ba351d`, `values~39acb81d`), and the 28 block rows took their new fingerprints. Appendix B keeps the count of 60: `emit` stays construct 44 as a `std` function (kind `calls`, 3), the `!` forms row counts `include_str!` alone; T123 removes construct 45. `docs/pom/*.md`, which document `ExprKind::Emit`, stay for T122. `README.md` (its output section and its list of what runs) and `GAPS.md` L75 followed in phase 17's fix round.

**Tests**: integration
**Gate**: golden

**Commit**: `docs(book): emit is a function in the book and the spec`

---

### T122: The `emit!` production leaves

**What**: Delete the `emit!` production (`parser/expr.rs:240-300`, `item.rs:489`, `msl.rs:299`) and its AST node; `emit!(` is A.1 rule 4's parse error with the help "write `emit(…)`".
**Where**: `crates/piperine-lang/src/msl/parser`
**Depends on**: T121
**Reuses**: T121
**Requirement**: CC-11 (AC 1)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `a_bang_form_is_a_parse_error` passes under `**Run variadics**` for `emit!`
  > The test walks a list of bang forms (one now); T123 adds `include_str!` to it.
- [x] Gate check passes: Golden

**Departures (T122)**: the production, `ExprKind::Emit` of the syntax tree and of the object model, their printer, lowering, walk, check, reflection, resolver, typing (`ModuleTyping::emit`), elaboration (`lower_emit`) and `ValueForm::EmitStatement` are deleted. `emit!(` is the macro `E0901` (A.1 rule 4) in an expression, a module body and a file's items, its help "write `emit(…)`" (`ParseDiagnostics::macro_error` takes the macro's name); the parse-time `E0601` and `E0602` went with the production (the spec's `E0602` is an elaboration code since T121, so its three parse fixtures left `msl/errors.rs`, and `every_parse_phase_row_has_a_fixture` counts 17). T118's twin `records/emit_bang.msl` is deleted and `emit_writes_the_records_it_wrote_before` states the records of `emit_call.msl` itself; the generated comment `// emit! to stream` reads `// emit to stream` (no golden holds it). `docs/pom/{model,mapping,reflection}.md` lose the node; B.1 construct 52 and 53 name `finish` and `check`.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(msl): the emit form is gone from the grammar`

---

### T123: `include_str` is a function; no `!` form remains

**What**: `pub const extern "intrinsic" fn include_str(path: str) -> str;` beside `parse_table`; the production and its 6 `.msl`, 21 Rust-test, 27 spec and 11 Book uses follow; A.1 rules 4 and 5 become design.md's one rule; Appendix B loses the `!` forms row and constructs 44 and 45 (S3).
**Where**: `crates/piperine-lang/std/io.msl`
**Depends on**: T122
**Reuses**: T118
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `a_bang_form_is_a_parse_error` passes whole and `include_str_is_a_std_function` passes under `**Run stddecl**`
- [x] The lexer has no token and the grammar no production for a `!` form; the revision note names S3
  > The first half holds (`a_bang_form_is_a_parse_error`). Unticked by phase 17 verification (P17-7) for the second, re-ticked by T114: `the_revision_note_names_every_special_case_removed` now exists and passes for S3.
- [x] Gate check passes: Golden, and `cargo test -p piperine --test book`

**Departures (T123)**: `include_str` is `LanguageItem::IncludeStr` (`io::include_str`), typed by `ExpressionTyping::include_str` (a call outside a `const` initializer is `E0610`, a path that is no literal `E0611`, now an elaboration code) and read through `Design::included_path` by the const evaluator, the file reader and the text resolver; `ExprKind::IncludeStr` (syntax tree and object model), its production, printer, lowering, `ValueForm::IncludeStr` and the parse-time `E0611` fixture are deleted, and `include_str!(` is the macro `E0901` with the help naming the function. Appendix A.1 rules 4 and 5 are one rule (the later rules move up one: the references to 6 and 8 follow); Appendix B loses construct 44 `emit` and 45 `include_str` (the `emit` kept in T121), the `!` forms row and the `calls` count, so it counts 58 (B.3.5 amendments 1 to 9); `b1_counts_58_constructs` (renamed in phase 17's fix round, it kept its old name here) asserts 58. `docs/pom/{model,mapping}.md` lose the node and renumber. The Book's engine part counts nine items, its `std::io` table names `include_str`, the 11 uses and four rows follow, and `types~e23ea6a6` replaces the claim of the `!` forms (its test is `no_built_in_bang_form_exists`). `std/io.msl` declares it beside `parse_table`; the engine table counts nine.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): include_str is a function and no bang form remains`

---

### Phase 18 tasks: B9 Names: glossary, one module layout, the IR

### T124: The glossary and the rename map

**What**: Review `data/glossary.tsv` (findings.md §1.3 (a); Q2) and write `data/dictionary.txt`; write `.specs/features/code-clarity/renames.tsv` with every declared name of §1.3 (b) and its new name (re-taken by the scan on this commit), the bare type names of §1.3 with their subject, and the module names of §1.3 (c).
**Where**: `.specs/features/code-clarity/renames.tsv`
**Depends on**: T85, T114, T123
**Reuses**: findings.md §1.3
**Requirement**: CC-05
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] Every row of the naming allowances has a row in `renames.tsv` or a glossary term; no new name collides in its scope (a unit test of `Glossary` over the map)
- [x] Gate check passes: Quick

**Departures (T124)**: The glossary and `dictionary.txt` already existed (T7); this task reviewed them against the scan and grew them: 101 glossary rows (the numeric types `f16..f128`/`i8..i128`/`u8..u128`, the circuits `rc`/`rl`/`rlc`, `db`, `vt`, the converters `pwm`/`adc`/`dac`/`pfd`/`sar`/`dff`/`tgate`/`tribuf`, the SPICE and Verilog-A spellings `pnjlim`/`limexp`/`chgtol`/`tnom`/`dtemp`/`absdelta`, the tool and standard-stream words `serde`/`faer`/`miette`/`toml`/`stdout`/`stderr`, the Rust words `pub`/`ref`/`impls`/`cfg`, the buck slice's `pgood`/`vin`/`vout`/`setpoint`, ...) and 132 dictionary words (plain words the dictionary lacked: `affine`, `undriven`, `untaken`, `radix`, `taking`, `uniqueness`, and the full words the renames produce: `declaration`, `stimulus`, `capacitance`, `milliseconds`, ...). Q2 holds: `eval`, `spec`/`specs` and `param` are glossary terms and have no row. One guard change: a numeric type spelling (`f64`, `u8`, `i128` at the start of a word) is one part of its own kind in `NameWords`, as a diagnostic code is, because the splitter dropped the digits and left a bare `f`, `u` or `i`; 5 cases pin it. That change and the new words took the naming allowance from 2 014 to 1 360 findings; the rows that closed were deleted, none raised. `renames.tsv` (7 columns: old, new, kind, crate, file, scope, task) holds 1 672 rows: every remaining `undeclared_words` row (1 360 findings, 1 244 distinct `file::name` keys) and every `repeated_type_names` row (300) of a type or trait (the variants that share a key with a type are covered by the type's row). The `task` column names the task that executes it (T126 ir, T127 `msl/`, T128 `pom/`, T129 `types/`, T130 `elab/` and the other front-end directories, T131 a language type that needs only its subject, T132 abi, T133 the sub-solvers, T134 solver, T135 plan/project/numbers, T136 the rest, T137 modules). A bare type name keeps the bare name only when it is the single holder of it (a word rename that takes an unused name, or the one existing holder); every other member takes its subject (`SyntaxExpression`, `BodyExpression`, `ReflectedExpression`, `DependencyWalk`, `UnrollHeld`, ...), so the final names are unique across the workspace and no rename takes a name that another file's type or trait holds today (the first pass claimed this without checking it; fix round 1 adds `RenameMap::collisions_with_declared`, run by `the_rename_map_is_complete_and_collision_free`, and re-named the seven rows that clashed with a type of another file: `Recv` to `MemberReceiver`, `V` to `StandardValue`, `TolComparator` to `ToleranceWatchComparator`, `EnvProbe` to `EnvironmentProbeDevice`, `Fns` to `LimitFunctions`, `Isource` and `Vsource` to `CurrentSourceDesign` and `VoltageSourceDesign`). The one cross-crate dependency: the IR's `Statement` takes the bare name, so abi's `Statement` becomes `ShapeStatement` in T126. Test-only types may repeat across files, so the map checks them per file. The module rows (39) include the M2 names of §1.3 (c): `core` to `circuit`, parser `base`/`entry` to `tokens`/`parse`, `sens` to `finite_difference_sensitivity`, ir `handle`/`written` to `reading`/`written_locals`, test support `alone`/`both`/`mixed`. `the_rename_map_is_complete_and_collision_free` (`tests/naming.rs`) holds the three claims: every new name is made of words and glossary terms, no two rows give one name to one place (a type or trait: the workspace), and every row of the two naming allowances has a row in the map. Two glossary rows name a name that the map renames (`rev`'s `diode_rev`): the task that renames it deletes the glossary entry (the guard says so).

**Note (fix round 1, from verification P18-3, P18-5, P18-7, P18-8)**: the naming scan did not see the named fields of an enum variant (`Expression::Math { f, args }`, `Stimulus { mag }`), so the allowance and the map missed them. `ScanVisitor::visit_item_enum` now records each named variant field as a field scoped `Enum::Variant`. This is the one allowed growth of an allowance in this phase, and it is a measurement fix, not a new tolerance: the findings it exposed, and the ones from the glossary rows demoted below, were measured once and entered at their measured count (`undeclared_words` 1 215 findings in 1 109 keys became 1 362 in 1 168); the IR's own were renamed on the spot, so no row of `piperine-ir` or `piperine-ir-fixtures` is among them, and every other finding has a `renames.tsv` row (169 rows added, 1 670 became 1 839; each row owned by the task of its crate). The executed IR renames: variant fields `args` to `arguments`, `f` to `function` (`Math`) and `limiter` (`Limit`), `x` to `unlimited` (`Limit`) and `abscissa` (`Table`, `TableSlope`), `mag` to `magnitude`, `cond` to `condition`, `op` to `operator`, `lhs`/`rhs` to `left`/`right`, `a`/`b` to `first`/`second` (`Same`), `e` to `expression` (`Cross`); the serde keys follow and the hand-written JSON of two IR tests follows them. Glossary: the rows that legitimised a Rust-only abbreviation with a cheap full word are gone (`kmax`, `osc`, `integ`, `rng`, `pod`, `err`, `rhs`, `lhs`), their uses have rows (task of the crate), and three tests whose names used them are renamed (`repoints/T126.tsv`); `sim` stays, redefined as the reserved `sim` stream of MSL text, and `io` stays, being the `std::io` namespace; five dictionary words were added (`inclusive`, `iterable`, `reversible`, `scrutinee`, `looked`). The map keeps its rows of executed renames with their file as it is today (the IR's `deps` rows now name `src/dependencies/`).

**Tests**: integration
**Gate**: quick

**Commit**: `docs(specs): the glossary and the rename map`

---

### T125: One module layout

**What**: Every `x/mod.rs` becomes `x.rs` beside `x/` (Q6); the hygiene test `mod_rs_declares_only` is replaced by `no_file_is_named_mod_rs`.
**Where**: `crates/piperine-repository-guards/tests/structure.rs`
**Depends on**: T124
**Reuses**: findings.md §1.10 M3
**Requirement**: CC-02
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `no_file_is_named_mod_rs` passes under `**Run structure**`; no `use` path changes
- [x] Gate check passes: Quick for every crate that had a `mod.rs`

**Departures (T125)**: 28 `x/mod.rs` moved to `x.rs` beside `x/` (`git mv`, so history follows): analog-solver 2 (`device`, `math`), lang 22 (`elab` and its `analog`, `consts`, `digital`, `functions`, `structure`, `structure/reach`, `value`; `msl` and `msl/parser`; `pom`, `pom/lower`, `pom/reflect`, `pom/resolve`; `types` and its `analog`, `carrier`, `generics`, `module`, `pattern`, `traits`, `value`), parity 1 (`scenario`), solver 3 (`analyses`, `core`, `protocol`). Not one `use` path, `mod` line or `#[path]` changed (rustc resolves both layouts to the same module). The findings counted 14 `mod.rs`: the tree had 28 by now. What followed: the three `undeclared_words` allowances that keyed a row by a `mod.rs` path (lang 20, solver 1, analog-solver 1) and the `file` column of `renames.tsv` were re-keyed (net zero, re-sorted); the analog-solver module list of `crate_boundaries.rs` names `math.rs`. `mod_rs_declares_only` (a 60-line ceiling on a file that no longer exists), its `ModRsFiles` helper, its three allowance rows and the three rows `renames.tsv` held for those helpers (1 672 rows became 1 669) are deleted; `no_file_is_named_mod_rs` (`tests/structure.rs`, over `StructureRules::mod_rs_files`, with a unit test of the rule) replaces it, and the ledger row that listed it as a dangling proof of C2 is deleted. `repoints/T125.tsv` records the replacement; no active feature cited the removed test in a proof line, so `repoint` rewrote nothing. `rs` is a glossary term now (`mod_rs`), with the three SPICE-diode names (`diode_rs…`) as its other-meaning names; T136 renames them and deletes that third column. The guard's module-file resolution still reads `mod.rs` and `x.rs` alike (it models rustc, not the layout). No doc cites a `mod.rs` path (`docs/spec`, `CLAUDE.md` and the architecture notes name directories), so none changed.

**Tests**: integration
**Gate**: quick

**Commit**: `refactor: one module layout, no file named mod.rs`

---

### T126: The IR's names

**What**: Rename the declared names of `piperine-ir` by `renames.tsv` (`Expr` → `Expression`, `Stmt` → `Statement`, …) and every use in the workspace.
**Where**: `crates/piperine-ir/src`
**Depends on**: T125
**Reuses**: T124
**Requirement**: CC-05
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `piperine-ir` has no row in the naming allowance; the printed IR text is unchanged (its keywords are not Rust names)
- [x] Gate check passes: Golden

**Departures (T126)**: 178 rows of `renames.tsv` were executed: the 162 of `piperine-ir` (45 types, 51 methods, 38 fields, 23 variants, 4 test functions, and the module `deps`), 15 of `piperine-ir-fixtures` and abi's `Statement`. Method (no rust-analyzer): a token-level rename (comments only inside backticks, a string only for `{name}` inline arguments, never a macro or `std::env`) over `piperine-ir` for every abbreviated name that has one new spelling, then a compile-driven loop (`cargo check --message-format=json`, the primary span of each unresolved-name error replaced, a struct shorthand kept as `new: old`) over the whole workspace until it built, then the word-named types by hand. Three rows are not the task's own: the module `deps` becomes `dependencies` here, not in T137, because its allowance row has to go with the crate's (`src/deps.rs` and `src/deps/` moved with `git mv`); the IR's `Statement` takes the bare name, so abi's `Statement` becomes `ShapeStatement` here (the transpiler's generated `use piperine_abi::raw::{.., ShapeStatement, ..}` and its printed struct follow, and so does the text of every compiled design: the cache hash changes); and 15 methods and fields of `piperine-ir-fixtures` that the IR's tests call under the same words as the IR's own (`stmt`, `env`, `ex`, `stim`, `int`, `un`, `col`, ...) are renamed with them (their `task` in the map is T126). Names that carry a subject are the bare types of the map: `Step` is `ContributionStep` and `StatementStep`, `Scope` is `WalkScope` and `PrintScope`, `Printer` is `IrPrinter`, the id types are `IrNetId` and `IrTypeId`, and `Expr`, `ExprId`, `Stmt`, `StmtId` are `Expression`, `ExpressionId`, `Statement`, `StatementId`. The IR's printed text is unchanged (`tests/text` goldens pass with no golden edited); one diagnostic would have changed (the four comparisons' variants are `LessThan` and so on, and the checker's messages printed their `Debug`), so `BinaryOp::diagnostic_name` (fix round 1: now the variant's full name, the spelling the transpiler prints) says `LessThan`, `LessEqual`, `GreaterThan` and `GreaterEqual` in the checker's messages. The IR's serde field and variant names follow the Rust names (nothing pins that JSON but the hand-edited IRs of `tests/model/check.rs` and `tests/text/print.rs`, whose keys, written as strings, follow: `exprs`, `stmts`, `ty`, `Stim`, ...); `a_finished_ir_has_no_mutating_operation` (fix round 1) guards every `impl` of the handle module whatever its type is called (and the `impl`s of `Ir` elsewhere), so a later rename cannot silence it; the handle types are `NatureHandle`, `FunctionHandle`, `InstanceHandle` and `NetHandle` (subject first, so T137's `reading` module does not stale them); one lang assertion read the `Debug` of an IR integer (`Int(1)`, now `Integer(1)`). Four tests were renamed (`repoints/T126.tsv`: `derives_imply_what_derivable_says`, `the_core_prints_are_unchanged`, `limit_and_stimulus_sites_are_indexed`, `the_node_table_names_nature_declarer_and_initial_value`); the first was cited by two closed features' `proofs.md`, which a rename does not rewrite, and this paragraph cites it, and `UnnamedTests::named_words` reads every `tasks*.md`, so it needs no row of `uncited_tests.tsv` (the first pass added one; fix round 1 deleted it). Allowances only fell: `undeclared_words` 1 360 to 1 215 findings (1 244 to 1 109 keys), `repeated_type_names` 300 to 237 rows (the 40 of the IR, and 23 of other crates whose twin in the IR was the only repeat: abi `FunctionSpec`, digital `NetId` and `NetSpec`, ...; their rename rows stay in the map and are now optional), and the 50 rows of `undocumented_items`, `impls_away_from_their_type` and `crate_docs`, two worklists and the ledger that keyed an IR name or the `deps` path were re-keyed net-zero. No doc names an IR item. Gates: build 0 warnings; guards 129; `piperine-ir` and `piperine-transpile` 331; `piperine-cli` `twins` and `book` 24; `piperine --test book` 358; `piperine-parity` 658; lang, plan, interp and api 1 933.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(ir): spell out the abbreviated names`

---

### Phase 19 tasks: B9 Names, front end

### T127: The names of `msl/`

**What**: Rename by `renames.tsv` the declared names of `piperine-lang/src/msl` (`Kw` → `Keyword`, `Punct` → `Punctuation`, `Lit` → `Literal`, `Pat` → `Pattern`, `Attr` → `Attribute`, `Dir` → `Direction`, `ident` → `identifier`, …) and every use.
**Where**: `crates/piperine-lang/src/msl`
**Depends on**: T126
**Reuses**: T124
**Requirement**: CC-05
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `msl/` has no row in the naming allowance
- [x] Gate check passes: Quick, and `cargo test -p piperine-api -p piperine-cli`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(msl): spell out the abbreviated names`

**Departures (T127)**: Method: declaration sites renamed from the rows' file and scope (a brace-matching pass, no token rename of bodies), then a compile-driven loop over `cargo check --workspace --all-targets` that renames each unresolved name at its error span (a struct shorthand kept as `new: old`); a name with several new spellings was chosen by the module path of the `use` prefix, a glob import or a qualifier. 180 rows of `msl/`; a variant glob-imported by `use Enum::*` (`Gt`, `Lt`, `Priv`, ...) became a silent binding and was renamed by hand in `lexer.rs`, `print.rs` and `parser/{diagnostics,entry}.rs` (the formatter tests caught it); the serde `from = "LiteralKindRepr"` string follows; `Dir` is now `Direction` in `docs/pom`. The Rust names of the POM docs that belong to `pom/` follow in T128.

---

### T128: The names of `pom/`

**What**: The same for `pom/` (`Decl…` → `Declaration…`, `res` → `resolution`, `krate` → `crate_name`, …); `docs/pom/` follows.
**Where**: `crates/piperine-lang/src/pom`
**Depends on**: T127
**Reuses**: T124
**Requirement**: CC-05
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `pom/` has no row in the naming allowance; `docs/pom/` names existing items
- [x] Gate check passes: Quick, and `cargo test -p piperine-api -p piperine-cli`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(pom): spell out the abbreviated names`

**Departures (T128)**: Method: declaration sites renamed from the rows' file and scope (a brace-matching pass, no token rename of bodies), then a compile-driven loop over `cargo check --workspace --all-targets` that renames each unresolved name at its error span (a struct shorthand kept as `new: old`); a name with several new spellings was chosen by the module path of the `use` prefix, a glob import or a qualifier. 298 rows of `pom/`; the POM's serde keys follow the Rust names (`crate_name`, `expressions`, `statements`, `declarations`, `expression_parent`, `resolution`, the `Declaration` variant), and the tests that hand-edit the design JSON (`tests/pom/{corpus,body,crates,reflect}.rs`) follow; `docs/pom` headings, signatures, field and variant-field tables and fences follow (`every_public_pom_type_has_a_heading`, `every_reflection_method_is_documented`, the fence doctests are green).

---

### T129: The names of `types/`

**What**: The same for `types/` (`Ty` → `CheckedType`, `Res` → `ResultType`, `Recv` → `Receiver`, `CoreSig` gone with T114, …).
**Where**: `crates/piperine-lang/src/types`
**Depends on**: T128
**Reuses**: T124
**Requirement**: CC-05
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `types/` has no row in the naming allowance
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(types): spell out the abbreviated names`

**Departures (T129)**: Method: declaration sites renamed from the rows' file and scope (a brace-matching pass, no token rename of bodies), then a compile-driven loop over `cargo check --workspace --all-targets` that renames each unresolved name at its error span (a struct shorthand kept as `new: old`); a name with several new spellings was chosen by the module path of the `use` prefix, a glob import or a qualifier. 33 rows of `types/`; the row `IntAbs` of `callee.rs` names a variant that file does not declare (it is the IR's, renamed in T126), so it closes with nothing to do.

---

### T130: The names of `elab/`

**What**: The same for `elab/` (`Env` → `Environment`, `Deps` → `Dependencies`, `init` → `initial`, …).
**Where**: `crates/piperine-lang/src/elab`
**Depends on**: T129
**Reuses**: T124
**Requirement**: CC-05
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `elab/` has no row in the naming allowance
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): spell out the abbreviated names`

**Departures (T130)**: 196 rows of `elab/`. The goldens, twins and Book outputs are unchanged. Outside `elab/`, `crates/piperine-api/src/source.rs` changed at three call sites, and `crates/piperine-api/src/project.rs`, `crates/piperine-api/src/session.rs`, `crates/piperine-parity/src/bench.rs` and `crates/piperine-parity/tests/parity/op.rs` changed too. the 75 test functions of the map's `function` rows were renamed with `repoints/T130.tsv`; thirteen of them were cited only by closed features' `proofs*.md` under their old names, which a rename does not rewrite, so this paragraph cites the new names (`UnnamedTests::named_words` reads every `tasks*.md`): a_site_under_an_if_is_refused_not_incorrectly_lowered, frequency_analysis_and_bound_step_lower, the_standard_library_digital_to_analog_gives_transition_the_level_of_its_input, division_by_zero_is_infinity_not_an_error, numeric_rows_lower_to_methods_and_checked_operations_to_pairs, the_standard_library_polynomial_helpers_fold, inherited_lexical_forms_tokenize, functions_constants_metas_and_generics_round_trip, construct_counts_58_constructs, frequency_analysis_kinds_and_bound_step_type, multiplicity_and_dtemp_bound_in_a_param_block_are_e0320_like_any_unknown_param, instance_name_types_as_the_pub_item, the_array_iterator_and_range_rows_type_check.

---

### T131: A bare type name takes its subject, front end

**What**: Each type name `piperine-lang` declares more than once or shares with another crate (`Step`, `Walk`, `Scope`, `Ctx`, `Frame`, `Site`, `Shape`, `Value`, `Key`, `Row`, …) takes its subject by `renames.tsv`.
**Where**: `crates/piperine-lang/src`
**Depends on**: T130
**Reuses**: T124
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `no_bare_type_name_is_declared_twice` passes with no row for `piperine-lang`
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `refactor(lang): each type name says its subject`

**Departures (T131)**: (P19-3 and P19-6 follow-ups: `krate` became `crate_id` for the `CrateId` fields, `crate_named` for `Design`'s lookup by name and `owning_crate` for the handles, not `crate_name`; `BinOp`, `SyntaxUnaryOp`, `Meta`, `MetaDoc`, `MslStep`, `Flow` and `HostSourceParam::V0/V1` took `BinaryOperator`, `SyntaxUnaryOperator`, `PomMetadata`/`SyntaxMetadata`, `PomDoc`, `SyntaxPlaceStep`, `IterationOutcome` and `Potential0/Potential1`; seven test names took names for what they test, `repoints/T130b.tsv`; `docs/pom` was rewritten to the current Rust names and `#### TypeId` is `#### BodyTypeId`.) Method: declaration sites renamed from the rows' file and scope (a brace-matching pass, no token rename of bodies), then a compile-driven loop over `cargo check --workspace --all-targets` that renames each unresolved name at its error span (a struct shorthand kept as `new: old`); a name with several new spellings was chosen by the module path of the `use` prefix, a glob import or a qualifier. 99 rows of `piperine-lang`: the types carry `Syntax`, `Reflected`, `Body`, `Declared`, `Pom` and the like; `docs/pom` follows for the reflection types (headings, `Name<'d>` signatures, mapping-table cells, fences, a variant spelled `Type::Path` stays `Path`). The data file `owners.tsv` row `Printer` is `SyntaxPrinter`; comments that name an old bare type in backticks are left for T140's guard, since a bare word such as `Path` or `Field` also names MSL syntax there.

---

### Phase 20 tasks: B9 Names, back end

### T132: The names of `piperine-abi`

**What**: Rename by `renames.tsv` (`ptr`, `buf`, `idx`, … ; `Eval` and `…Spec` stay, Q2) and every use, the transpiler's printed text included; the goldens move by identifier only.
**Where**: `crates/piperine-abi/src`
**Depends on**: T126
**Reuses**: T124
**Requirement**: CC-05, CC-09
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the naming allowance
- [x] `git diff --word-diff` of `crates/piperine-transpile/tests/golden/` shows renamed identifiers and nothing else (pasted in the commit body)
- [x] Gate check passes: Golden

**Departures (T132)**: the 43 rows of `renames.tsv` owned by T132 were executed (24 types, 1 trait, 11 fields, 5 methods, 1 variant, 1 test function) with rust-analyzer's rename over the whole workspace (a script finds each declaration from its row and asks the server for the rename, so uses, imports, struct shorthands and inline format arguments follow). The embedded names of generated code were then spelled by hand in `piperine-transpile/src/print` (`DeviceEval`, `DeviceReact`, `DeviceValues`, `DeviceFlow`, `CallModule`, `RawShape`, `ShapeCell`, `ShapeField`, `ShapeLayout`, `ShapeBuffer`, `ShapeFunctionSpec`, `cx_.jacobian()`, the `initial_value:` pin field, and the `RESERVED` list of names an MSL name must not shadow); the five goldens moved by identifier only (`git diff 5b8b727b2 abf587233 --word-diff=porcelain` of `tests/golden/`, by token count, shows only renamed spellings: `Cell`→`ShapeCell` 58, `Eval<'_>`→`DeviceEval<'_>` 18, `FunctionSpec`→`ShapeFunctionSpec` 26 (`s.function(` and `..::default()`), `init:`→`initial_value:` 7, `cx_.jac()[n]`→`cx_.jacobian()[n]` 13, and per file 5 each `ShapeBuf`→`ShapeBuffer`, `Shape`→`RawShape`, `Module`→`CallModule`, `Flow`→`DeviceFlow`, `React`→`DeviceReact`, `Values`→`DeviceValues`, plus the reordered `use` lists; no other token changes; the spellings, `Cell`, `Eval<'_>`, `FunctionSpec`, `ShapeBuf`, `Module`, `Flow`, `jac`, ... to the new ones). The names `thunk::module` and `thunk::library` stay (not rows of T132; findings.md 1.2). The Book's Rust device listing and its four abi block fingerprints (`tests/book/inventory.tsv`), and the one source assertion of `tests/book/compiler.rs`, follow. One test was renamed (`repoints/T132.tsv`). Allowances only fell: the 15 `undeclared_words` and 20 `repeated_type_names` rows of piperine-abi are gone, with 8 `repeated_type_names` rows of other crates whose abi twin was the only repeat; the abi-keyed rows of `undocumented_items`, `impls_away_from_their_type` and `test_only_items` were re-keyed net-zero.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(abi): spell out the abbreviated names`

---

### T133: The names of the two sub-solvers

**What**: The same for `piperine-analog-solver` and `piperine-digital-solver` (`dt`, `h` → `time_step`, `jac` → `jacobian`, `coeffs`, `tol`, one-letter fields → the quantity's name).
**Where**: `crates/piperine-analog-solver/src`
**Depends on**: T132
**Reuses**: T124
**Requirement**: CC-05
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] Both crates have no row in the naming allowance
- [x] Gate check passes: Quick, and `cargo test -p piperine-solver`

**Departures (T133)**: the 122 rows owned by T133 (41 types, 1 trait, 43 fields, 25 methods, 10 test functions, 2 variants) were executed with rust-analyzer\'s rename over the workspace, as in T132; three method rows (`set_src_scale`, `propose_dt`, `reject_dt` on `ScriptedDriver` and `StepperStrategy`) were closed by the renames of the trait\'s other implementors, and two fields of enum variants (`DagStep::Relax.fns`, `NetWriter::Function.k`) were renamed by a scope that names the variant. Two rows of the map changed: the two test types `Env` of `piperine-digital-solver/tests/engine/{functions,reactions}.rs` were both mapped to `DeviceEnvironment`, which `collisions_with_declared` refuses once both are executed, so they are `FunctionEnvironment` and `ReactionEnvironment`. Five tests were renamed (`repoints/T133.tsv`) and seven renamed tests (five unit tests of `math/integration.rs`, two of `assembly`) that closed features\' proofs cited are unnamed now: `uncited_tests.tsv` holds seven new verdict rows. Allowances only fell (the sub-solvers\' `undeclared_words` and `repeated_type_names` rows are gone, with the rows of other crates whose twin was the only repeat; abi-style re-keys of `undocumented_items` and worklists net-zero).

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(analog-solver): spell out the abbreviated names`

---

### T134: The names of `piperine-solver`

**What**: The same for `piperine-solver`: `dt_min`, `prev_h` and their kin, the two `AnalysisKind`s of the crate take their subject, `Step`, `Source`, `Held`, `Outcome`, `Bound` take theirs.
**Where**: `crates/piperine-solver/src`
**Depends on**: T133
**Reuses**: T124
**Requirement**: CC-05
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the naming allowance or in `no_bare_type_name_is_declared_twice`
- [x] Gate check passes: Quick, and `cargo test -p piperine-api`

**Departures (T134)**: the 133 rows owned by T134 were executed with rust-analyzer's rename over the workspace, as in T132 (six struct shorthands of `SpPort` in `sp.rs` tests needed `reference_impedance: z0` by hand). Seventeen tests were renamed (`repoints/T134.tsv`): their rows of `uncited_tests.tsv` were re-keyed with their verdicts, or, where the closed features cited the old name, given a new verdict row. Allowances only fell: the crate's `undeclared_words` and `repeated_type_names` rows are gone, other allowance rows and worklists keyed by a renamed item were re-keyed net-zero.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): spell out the abbreviated names`

---

### T135: The names of plan, project and numbers

**What**: The same for `piperine-plan` (`Stim` → `Stimulus`, …), `piperine-project` (`dir` → `directory`) and `piperine-numbers`.
**Where**: `crates/piperine-plan/src`
**Depends on**: T134
**Reuses**: T124
**Requirement**: CC-05
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The three crates have no row in the naming allowance
- [x] Gate check passes: Golden

**Departures (T135)**: the 50 rows owned by T135 were executed with rust-analyzer's rename over the workspace, as in T132. The embedded runtime of generated code spells two numbers types (`rt.rs`, `rt/widths.rs`, `print/expression/widths.rs`): `rt::WideUInt` and `rt::WideInt` are `rt::WideUnsignedInteger` and `rt::WideInteger` in the printed text, by hand; no golden holds them. Five tests were renamed (`repoints/T135.tsv`) and their `uncited_tests.tsv` rows follow. Allowances only fell.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(plan): spell out the abbreviated names`

---

### T136: The names of transpile, interp, api, cli, parity and the support crates

**What**: The same for the remaining crates. A renamed public item of `piperine-api` is followed by the Book, `examples/` and the tests in this commit (CC-09 AC 2).
**Where**: `crates/piperine-api/src`
**Depends on**: T135
**Reuses**: T124
**Requirement**: CC-05, CC-09 (AC 2)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] No crate but `piperine-lang` has a row in the naming allowance
  - Note: the rows left outside `piperine-lang` are the module rows of T137 (`config`, `iv`, `num`, `sens`, `rt`, `int`), and the nineteen embedded-runtime rows of `src/rt/*.rs` (the twelve named in T136's Departures and seven more, among them `Extrapolation` and the four `to_int`/`to_uint` rows), which moved to T137 (coordinator decision, logged for T155: goldens may move there, by identifier). The nine twin-named tests are named exceptions, not renames: they mirror the ngspice netlist names of the frozen twins, so the glossary holds them as compound terms (`diode_iv`, `delay_tline`, `tran_dq`, `sens_divider`, `temp_res`, `tnom_res`, `isrc_r`), never as plain words (a plain `iv`, `sens` or `res` would clear every unrelated use: fix round 1 of the verification of this phase), `diode_rs` and `diode_rev` are glossary terms of their own too (no longer third-column entries of `rs` and `rev`), and the twin rows are gone from the map and the allowance; the module rows `iv` and `sens` and the lang `res` (resolution) rows stay.
- [x] `every_row_names_an_existing_test` passes under `**Run book**`; `cargo test -p piperine --test book` passes
- [x] Gate check passes: Golden

**Departures (T136)**: the rows owned by T136 were executed with rust-analyzer's rename over the workspace, as in T132, with two groups settled by the coordinator (see the Note under the first box) (their rows stay in `renames.tsv` and their allowance rows stay): (1) the nineteen rows of the embedded runtime that generated code spells (`src/rt/{real,int,pin,control,commits,table}.rs`: `Real`, `Dual` and its `v`/`d`, `Int`, `UInt`, `Field`, `Tag`, `Depth`, `Index`, `Entry`, `xs`, `ys`, ...): the goldens spell them, and design.md "What may move" lets the runtime's names move goldens only in T132 and T137, so T136 stops short of them (the executed rename was reverted, `rt/*.rs` and the call sites in `piperine-lang/tests/elab_values/values.rs` and the transpile tests are as at the base; the unit test of `rt/real.rs` names the interpreter's renamed `InterpreterDual`); T137, which moves the `rt` path and may move goldens by identifier, can take them. (2) The nine tests of `tests/scenarios.rs` and of `piperine-parity/tests/parity/` named after their twin (`diode_rev`, `diode_rs`, `diode_iv`, `isrc_r`, `delay_tline`, `sens_divider`, `temp_res`, `tnom_res`, `tran_dq`): `every_twin_has_a_scenario_test` and the Book's `every_circuit_of_the_comparison_table_has_a_twin_and_a_scenario_test` look for `fn <twin>() {`, and the twins are frozen, so the tests keep their names (the glossary holds `diode_rs` and `diode_rev` as compound terms like the other seven twin names, and their map and allowance rows are gone; the two other SPICE diode names of the `rs` row were renamed and left). (3) Nothing else. By hand: `SpPort`/`Panel` struct shorthands rust-analyzer left unresolved, `P._x` is `_unused_abscissa` (the underscore keeps the field unread without a lint), the five rows whose scope named a variant or type renamed earlier in the run (`Analysis::Sens`, ...) were run with the new scope. Map rows changed: the test types that two or three files each declared under one new name, which `collisions_with_declared` refuses once every file is executed, take a file subject (`WalkLaboratory`, `StimulusLaboratory`, `TermsLaboratory`, `GenericRectangle`, `TermsRandomNumberGenerator`). 150 tests were renamed (`repoints/T136.tsv`; proofs of closed features that cite a renamed unit test were rewritten in place, `parity_oracles.tsv` and `duplicate_tests.tsv` re-keyed). `CLAUDE.md` names `ApiProject` and `ApiVerdict`. No Book listing, example or twin names a renamed api item. Allowances only fell.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(api): spell out the abbreviated names`

---

### Phase 21 tasks: B9 Modules and crates

### T137: Module names say what they hold

**What**: Rename by `renames.tsv`: `elab` → `elaboration`, `rt` → `runtime`, `piperine-solver/src/core` → `circuit`, `deps` → `dependencies`, `diag` → `diagnostic`, `ty` → `checked_type`, `pat` → `pattern`, `iv` → `initial_value`, `num` → `number`, `sens.rs` → `finite_difference_sensitivity.rs`, parser `base.rs` → `tokens.rs`, `entry.rs` → `parse.rs`, `ir/src/{handle,written}.rs` by content (M2). The generated code's `rt::` path follows; goldens move by identifier only.
**Where**: `crates`
**Depends on**: T131, T136
**Reuses**: T124
**Requirement**: CC-02, CC-05
**Lane**: single
**Executor**: Sonnet

**Note (from T136)**: T137 also executes the nineteen embedded-runtime rows (the twelve listed, `Extrapolation` and the `to_int`/`to_uint` rows among the others) that T136 handed over (`piperine-transpile/src/rt/*.rs`: `Real`, `Dual` and its `v`/`d`, `Int`, `UInt`, `Field`, `Tag`, `Depth`, `Index`, `Entry`, `xs`, `ys`, `concat`), together with the `rt` path move; the goldens move by identifier only there.

**Done when**:

- [x] `no_module_is_named_for_no_concern` passes under `**Run structure**` with no allowance row
- [x] The golden word-diff holds identifiers only (pasted in the commit body); `CLAUDE.md`'s paths follow
- [x] Gate check passes: Golden, and `cargo test -p piperine-api -p piperine-cli`

**Departures (T137)**: the 49 rows of `renames.tsv` owned by T137 were executed: 30 modules (the task's list, and the test and fixture modules `mixed`, `alone`, `both`, `entry` and `consts`) and the 19 rows of the embedded runtime that T136 handed over (10 types, 5 methods, 4 fields). Method: rust-analyzer's rename over the workspace, driven by a script that finds each `mod x;` (or declaration) from its row and applies the server's edit (a module rename moves its file and its directory with `git mv`, so history follows), as in T132; the runtime rows were renamed the same way from their declaration. What the server does not follow was done by hand: 45 `crate::elab::` and `pub(in crate::elab)` paths in `elaboration/constants/evaluator/*` and the lang tests; the text of `runtime.rs` (the `include_str!` paths, the file names `runtime.rs`, `runtime/integer.rs`, ..., and the `ROOT` text with its `pub mod integer;` and re-exports); the generated code's spelling in `print/` (`runtime::`, `RuntimeReal`, `RealDual`, `.value` and `.derivatives` of a dual, `UnsignedInteger`, `Integer`, `ControlIndex`, `ControlDepth`, `PinField`, `PinTag`, `.to_integer`, `.to_unsigned_integer`, `LevelWords::concatenate`), `RESERVED` in `print/text.rs` (`runtime`, `RuntimeReal`, `RealDual` in place of `rt`, `Real`, `Dual`) and its test rows, the cache file `runtime.rs`, and the test probes' own root texts (`tests/print/probe.rs`, `number_widths.rs`). The goldens (`tests/golden/*.rs`) moved by identifier only: `rt` to `runtime`, `Real` to `RuntimeReal`, `Dual` to `RealDual`, `.v` to `.value`, `.d` to `.derivatives` (the word-diff is in the commit body); the text of every compiled design changes, so every cache key changes with it. Two tests follow the reserved name: `Names::runtime` of `tests/analog/differential.rs` names its module `Runtime` (it exercised a module whose printed name equals the reserved module name, `rt_`, now `runtime_`), and `tests/book/compiler.rs` asserts `R: RuntimeReal` and `RealDual::<2>`; the Book listing of the resistor's analog block (`compiler#3`) says `R: RuntimeReal` and its inventory fingerprint is re-keyed (no other block changed). Data that keys a path: `worklists/*.tsv`, `renames.tsv`'s `file` column, `uncited_tests.tsv`, `std_items_found_by_spelling.tsv` were re-keyed by the git rename list (153 files); `allowances/*/{undocumented_items,impls_away_from_their_type,crate_docs}.tsv` were re-keyed net-zero (every row that moved, unlisted equals stale), `undeclared_words` rows of the renamed modules were deleted (13 transpile, 10 lang, 3 analog-solver, 1 solver), none raised; the root docs of `piperine-parity`, `piperine-device-fixtures` and `piperine-ir-fixtures` name `mixed_design` and `single_body`. Nine tests of closed features are cited by a `Proof:` line of `tasks.md` and `proofs.md` as `rt::...::tests::...`: the nine lines name `runtime::...` (`runtime::integer::tests` for `int`), as T136 did for the renamed tests; the two `**Run rt**` lines of `composite-values` and `unknown-semantics` filter `runtime::`; the Book inventory's `covered_by` of the 34 `mixed` rows names `book::mixed_design::`. `docs/pom` cites `src/pom/declaration.rs` and `src/pom/standard_library.rs`; `CLAUDE.md` and `GAPS.md` name `elaboration/`, `runtime/` and `circuit/circuit.rs`. The rows stay in `renames.tsv` (the file column follows the move); the module `int` of the runtime is `integer`, so the generated file is `runtime/integer.rs`. Gates: build 0 warnings (the four `--no-run` lines too); guards 134; lang, lang-fixtures, ir, ir-fixtures, analog-solver, digital-solver, solver, device-fixtures, abi, numbers, transpile, api, cli, plan, interp, project, parity 3 823; `piperine --test book` 358 and `--test integrated` 42.

**Tests**: integration
**Gate**: golden

**Commit**: `refactor: module names say what they hold`

---

### T138: `piperine-interp` becomes `piperine-interpreter`

**What**: Rename the crate (directory, every `Cargo.toml`, every `use`), `repoint` with `rename-crate` over every feature and this file, the Book's organization chapter, `CLAUDE.md`, `AGENTS.md`, `README.md`, `GAPS.md`, `ROADMAP.md` (Q3).
**Where**: `crates/piperine-interpreter`
**Depends on**: T137
**Reuses**: T4's `rename-crate`
**Requirement**: CC-05
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `grep -rw piperine-interp` and `piperine_interp` find nothing outside `proofs*.md` and `retired.tsv`
- [x] Gate check passes: Ledger, and `cargo test -p piperine-interpreter -p piperine-cli --test twins`

**Departures (T138)**: the crate moved with `git mv` (`crates/piperine-interp` to `crates/piperine-interpreter`, and its allowance directory), and every `Cargo.toml`, `use`, path, doc and data file of the tree names the new name (a script over `git ls-files`, hyphenated and underscored spellings, whole words only; `Cargo.lock` follows); `repoints/T138.tsv` (`rename-crate`) rewrote the `-p` flags and prefixes of the features' cargo commands and the inventory. The first box is met except in the code-clarity feature's own narrative files (`spec.md`, `design.md`, `findings.md`, `suite-report.md`, `verification.md`, `tasks.md`) and the map `repoints/T138.tsv`: they name the old crate as the subject of the rename (the T138 heading, spec Assumption 15, the measurements of earlier phases and the old paths of tasks already done), and rewriting them would erase what the rename was; 39 lines. The Book's organization chapter (the crate graph) and `CLAUDE.md`, `AGENTS.md`, `README.md`, `GAPS.md`, `ROADMAP.md` name `piperine-interpreter`; no Book block fingerprint moved. Gates: build 0 warnings (four `--no-run` lines too); guards 134 (the proof ledger included); `piperine-interpreter` and `piperine-cli` 216 (`twins` among them); `piperine --test book` 358.

**Tests**: integration
**Gate**: ledger

**Commit**: `refactor: rename the interpreter crate`

---

### T139: `piperine-lang` becomes `piperine-language`

**What**: The same for `piperine-lang` (spec Assumption 15); this file's `**Build**` and `Run` lines follow.
**Where**: `crates/piperine-language`
**Depends on**: T138
**Reuses**: T138
**Requirement**: CC-05
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `grep -rw piperine-lang` and `piperine_lang` find nothing outside `proofs*.md` and `retired.tsv`
- [x] Gate check passes: Ledger, and `cargo test -p piperine-language`

**Departures (T139)**: same method as T138 (`git mv` of the crate and of its allowance directory, a script over `git ls-files` for the hyphenated and underscored spellings with whole-word matching, `repoints/T139.tsv` for the cargo commands; `Cargo.lock` follows). Two departures. (1) `piperine-lang-fixtures` becomes `piperine-language-fixtures` (and `piperine_lang_fixtures` its underscored form), which the task does not list: `grep -w piperine-lang` matches the first word of `piperine-lang-fixtures`, so the first box cannot be met with the fixtures crate left behind, and a crate named by the abbreviation beside one spelled out would be the inconsistency the phase removes. The crate table, `target_plan.tsv`, the dependency graph guard and `KEPT_CRATES` follow. (2) The first box is met except where the old name is the subject: the code-clarity feature's own narrative files (`spec.md`, `design.md`, `findings.md`, `suite-report.md`, `verification.md`, `tasks.md`), `repoints/T139.tsv`, and the compounds `piperine-lang-server` (the deleted crate) and `piperine-lang-level` (two sentences of `declared-language-surface`), which are other names that `-w` also matches; the retired test name `hygiene_guard_lives_in_piperine_lang` is one word. The frozen fixture directory `tests/fixtures/preformat/crates/piperine-lang` moved to `.../piperine-language` (a path mirroring the shipped file's, its files unchanged but for the same text rename as the shipped ones), and the formatter test that walks it passes. Nineteen rows of `allowances/proof_ledger.tsv` (the code-clarity proofs of `refusals`, `stddecl` and `variadics`, dangling until the crate had its name) are deleted: the ledger guard names them. The `> Until T139 renames the crate` note under the Run lines is left as written. Gates: build 0 warnings (four `--no-run` lines too); guards 134; lang, language-fixtures (doctests included), transpile, api, plan, interpreter, cli, project, parity with `piperine --test book` and `--test integrated` 3 363 passed.

**Tests**: integration
**Gate**: ledger

**Commit**: `refactor: rename the language crate`

---

### T140: The naming guard is strict

> **Note (coordinator, from the Phase 19 re-verification 2):** strengthen `every_rust_looking_name_of_the_docs_is_declared` (crates/piperine-lang/tests/pom/docs.rs) before or with the strict guard: (N1) split composite backticked spans (signatures, generics like `Option<ReflectedBinding<'d>>`, struct-like cells) into their identifiers and `A::b` pairs and judge each; (N2) judge a variant list against the enum it follows, so a stale type name spelled like some variant (`Index`, `Path`, `Field`) no longer passes.

**What**: Delete the naming allowances (every crate is empty); add `no_renamed_name_survives_in_a_comment` over `renames.tsv`'s old names in comments, doc comments and diagnostics' prose.
**Where**: `crates/piperine-repository-guards/tests/naming.rs`
**Depends on**: T139
**Reuses**: T7
**Requirement**: CC-05 (AC 1), CC-10 (AC 4)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `every_declared_name_is_words_or_glossary`, `no_bare_type_name_is_declared_twice` and `no_renamed_name_survives_in_a_comment` pass under `**Run naming**` with no allowance
- [x] Gate check passes: Quick


**Departures (T140)**: (1) `every_rust_looking_name_of_the_docs_is_declared` (`crates/piperine-language/tests/pom/docs.rs`) splits a composite backticked span into its camel-case words and `Type::member` paths and judges each (N1), and judges the first cell of each row of a `Variant` table against the enum named by the heading above it (N2); two planted cases pin both. It found stale names, fixed in `docs/pom`: `Reflect::attr` (now `Reflect::attribute`, three rows of `mapping.md`), the `BodyStatementKind` row `ReflectedExpression { expr, .. }` (now `Expression { expression, .. }`) and `&'d TypeKind` (now `BodyTypeKind`); standard-library names, MSL examples and the `FsPath` alias are listed beside `MSL_NAMES` and `OTHER_CRATES`. (2) The 25 empty naming allowance files are deleted and the allowance loop of `the_rename_map_is_complete_and_collision_free` is gone: the two naming guards pass with no allowance. (3) `no_renamed_name_survives_in_a_comment` (`tests/naming.rs`) over the new module `renamed_names.rs` (a file cut into code, comment and literal text, and `RenamedNames`): an old name of `renames.tsv` is retired when no code, no string literal and no `.msl` file spells it any more, and every backticked or bracketed name of a comment, doc comment or literal that is retired is a finding naming the new spellings. A name some code or MSL still spells (`UInt`, `Int`, `Expr`, the twin test names `diode_rev` and `diode_rs`) is not retired, so the twins need no row and `diode_rev`/`diode_rs` have no map or allowance row left. The first run found 11 mentions (`Site`, `TypeKind`, `AnalysisKind`, `NetSpec`, `Entry`, `Project`), fixed in the comments; before it, a comment sweep (script, not guard) renamed 95 retired names in 53 files and repointed 19 broken intra-doc links of renamed items. Limits, written down: a retired name that is also a live name elsewhere is not found (its comments are checked by the reader and the verifier), and about 30 older broken intra-doc links of `piperine-language` (`Elaboration::..`, `Frame`, `Constant`) and `piperine-abi` were not caused by a rename of the map and are not covered. The guards crate's `deny(missing_docs)` and `every_item_is_documented` forced 17 one-line `///` on the new module's items (the only doc comments written in this phase), and the proof-ledger row `code-clarity C17` that waited for the test is deleted. Gates: build 0 warnings (four `--no-run` lines too); guards 138; `piperine-language` and `piperine-transpile` 1 652. **Fix round 1 (P21-1 to P21-5)**: (a) the guard's `live` set is now code, `.msl` texts and raw-string literals only (the form the fixtures write MSL in), so a retired name in a plain string literal is a finding and no longer shields the comments that spell it; the bare-bracket spans were dropped (prose such as a list of printed cells, `writes [T0]`), links are the backticked ones; a unit test pins the literal case. It surfaced about 130 mentions (`ShapeBuf` in an assert message and ten comments, `propose_dt` and `reject_dt` in `step_fold.rs` and 15 comments, `Stmt`, `Eval`, `React`, `Netlist`, `Scope`, fixture type names such as `FlakyG`), all renamed to the current names; the two panic texts name Rust identifiers and changed with them, no user-facing diagnostic changed. The one explicit kept list (`RenamedNames::KEPT_NAMES`, each with its reason): the MSL grammar productions `sigtype`, `signal_decl`, `nature_decl`, `module_decl`, `fn_decl`, and the Book block tag `diag`, which the grammar tables of `msl/ast.rs` and the parser spell as Appendix B does. Limits stand: a retired name that is also live in code or MSL is not found. (b) `msl/parser/checked_type.rs`, which holds the grammar of types, is `type_syntax.rs` (departure from the design's single target `checked_type` for both `ty` modules; the `renames.tsv` row says `type_syntax`; `types/checked_type.rs` keeps the name, it holds `CheckedType`). (c) the two naming guards call `Findings::assert_none` and never read an allowance file; `RenameMap::allowance_keys` and `RenameRow::allowance_key` are deleted. (d) `CoreNet` and `CoreNetKind` are `CircuitNet` and `CircuitNetKind`, the inner module `circuit::circuit` is `circuit::instance`, and the `//!` of `circuit.rs` lists the module's real children. (e) the `int` row of `renames.tsv` names `src/runtime.rs`; `DigitalNetSpec::analog_windows` keeps its owner in `bind.rs`; `single_body::Alone` and `backend_pair::Both` keep the names of their types (noted, not renamed). **Fix round 2 (P21-R1 to R3)**: (R1) nine mentions the sweep made false are restored: the ngspice card `V1` (`source_host/host.rs` four lines, `analyses/tf.rs`), the MSL module `Obs`, the type `FlakyConductance` of `mixed_design.rs` (not `ProtocolFlakyConductance`), the export key `delay_tline_ac`; and the divider's output `v_mid` in the derivative notation of three solver test files. The whole comment diff of the sweep (about 450 changed names) was re-read by pair; that sentence was wrong: fix round 3 found and corrected the pairs it did not cover (see below), the device-fixture shape docs name the type that `module::<T>("Name")` registers. The guard now counts the literals of test code as live (they hold MSL sources, ngspice cards and export keys, the sources of other languages) beside code, `.msl` text and raw strings; a plain literal of product code is a message and is judged; a unit test pins both sides. (R2) the `ShapeBuffer::shape` `compile_fail` doctest spells `ShapeBuffer` and is pinned to `E0597`, the borrow it shows. (R3) the developer-facing assert texts `"ShapeBuffer: ..."` (`abi/src/shape.rs`) and `propose_time_step`/`reject_time_step` (`step_fold.rs`) are renamed, as fix round 1 said they were. **Fix round 3 (P21-R2-1, P21-R2-2)**: the pairs the sweep got wrong are corrected: the `SAFETY` comments of `abi/src/thunk.rs` name `raw::CallEval`/`raw::CallReact` (the pointee), not the lenses; `Statement::Expression` in `exits.rs`; `RuntimeReal` in `runtime/real.rs`; `AnalysisContext::..` in `solver.rs` and `context_init.rs`; `RawShape::cell_lens` in `device.rs`; the Book block tag `diag` in `tests/book/support/inventory.rs`; the netlist names of `analyses/tf.rs` are written outside backticks. Every comment pair of the sweep whose old name has two or more new names in `renames.tsv` (153 old names, 134 changed pairs) was then read in context, with its verdict, in `.specs/features/code-clarity/sweep_pairs.tsv`; those not in that file have one new name and the crate decides nothing. The guard now lets the plain literals of test code keep a name live only for the comments of test files: a stale test message no longer shields a product comment (unit test with a test literal, a test comment and a product comment). Gates are in the commit message of the fix. **Fix round 4 (P21-R3-1)**: the twelve `ElaboratorScope::x` comments name the part that owns `x`: `ValueScope::{let_sources, unrolled, decisions, keys, loops, pending}`, `AnalogScope::{conditions, in_analog_block, values}`, `DigitalScope::handles` (`AnalogScope::values` in `analog/symbolic.rs` too: `ElaboratorScope::values` exists but is the `ValueScope`, not the expansion environment the line means). The class is now checked mechanically: `every_member_path_of_a_comment_names_a_member_of_its_type` (`tests/naming.rs`, over the new module `member_paths.rs`, `DeclaredMembers`) parses every `.rs` file with `syn`, records for each struct, enum, union, trait and type alias of the workspace its fields, variants, the `fn`s, consts and associated types of every impl block in any file (trait impls included, and the members of a workspace trait the type implements; an alias resolves to its target; `#[derive(Default, Clone, PartialEq)]` give `default`, `clone`, `eq`), and fails on every backticked `Type::member` of a comment or doc comment (cut by `SourceSegments`) whose `Type` the workspace declares and has no such member. In a path the first capitalised segment is the type (`crate::x::Type::member`, `Type<'d>::member`, `Type::<T>::member`); `Self` is skipped. What is not judged: a type the workspace does not declare (std, faer, serde, cranelift, and retired names, which `no_renamed_name_survives_in_a_comment` covers); `Option` (`DeclaredMembers::EXTERNAL_NAMES`, std); a pair MSL spells or declares (the paths, enum variants, struct fields and impl `fn`s/consts of `.msl` files, raw-string literals and the literals of test code, which hold the MSL sources of tests); five MSL forms comments write as examples with no MSL text behind them (`DeclaredMembers::MSL_EXAMPLE_PATHS`, each with its reason: `Enum::Variant`, `Phase::Data`, `Point::default`, `Pair::new`, `Owner::WIDTH`). Limits, written down: a type name declared twice is judged against the union of the members of every declaration (a member of the wrong same-named type passes); a member that exists on the named type passes even when the prose means another type's (as `ElaboratorScope::values` did); members made by a macro, a blanket impl or a derive other than the three are unknown (none is cited today); a lowercase `module::item` path and `Type::{a, b}` groups are not judged. The first run found 130 references (115 after counting MSL texts' paths, 99 after reading MSL declarations): 85 were stale names renamed for the Rust item they cite and are corrected to the true owner (`PlanMode::*` ×14 and `PlanSource::*` ×8 in plan/transpile, `PlanPins::*` ×5, `ChildValue::Expression` ×7, `Text::identifier` ×7, `StructureLowering::*`/`FunctionLowering::*`/`StructureTables::*` ×11 in place of the gone `Elaboration::*`, `TableCell::*` ×6, `EngineOutcome`/`EngineMode`/`SideOutcome` ×5, `AnalogReference::index` ×3, `Stamp::RightHandSide` ×4, `Expression::Param`, `Expression::OptionPart`, `DigitalReaction::on`, `WalkValue::Unread`, `ReflectedBlock::node` ×2, `DesignBuilder::build`, `ModuleTyping::binding_type`, `RawShape::cell_lens`, `NgspiceReference::Skipped`, `NanSource::eval`, `ConstEval::value`; the two `DcSolver::solve_*_stepping` links name `GminStepping::converge` and `SourceStepping::converge`, the strategies that ramp the scales); 3 were std's `Option` (13 before MSL texts were counted) and one `PiController::default` from a derive (both now understood by the check); the five example forms above are listed. Reading the sweep's pairs again found three more stale names the check cannot see (their owner is not a declared type): `Cell` (`TableCell`) in `api/tests/root_surface/host_ii.rs`, `Walk::analog` (`InterpreterWalk::analog`) in `interpreter/src/walk.rs`, `Index` (`ControlIndex`) in `runtime/control.rs`; corrected. `.specs/features/code-clarity/sweep_pairs.tsv` is regenerated with a `line` and a `checked` column: `read` (95 rows, read in context in this round, the verdict that reader's; the 14 `Scope` rows carry their true verdict, 12 wrong in the sweep and corrected, 2 right) or `mechanical` (39 rows that write `New::member`, proved by the member check, which proves the member exists on the named type, not that the type is the one meant). The round-3 template sentence is gone. Unit tests: a planted unresolved member (`Lowering::pending` where `Lowering` holds `values`) and a planted unknown variant are found while fields, variants, methods, trait members, consts, aliases and turbofish paths resolve; MSL declarations and a derive resolve while an undeclared variant in the same test file is found; a workspace plant (`ElaboratorScope::loops` restored in `value/control.rs`) fails the guard. Comments only outside the guards crate; no allowance added.

**Tests**: integration
**Gate**: quick

**Commit**: landed as `refactor(code-clarity): T140 docs-name check judges composite spans and variant tables; comment sweep`, `test(guards): naming allowances are deleted, the naming guards are strict` and `feat(guards): T140 no renamed name survives in a comment`

---

### Phase 22 tasks: B10 Words, front end

### T141: Doc comments: `msl/` and `pom/`

**What**: A `///` on every struct, enum, trait, alias, method and function of the two directories, and on each field and variant whose meaning its name and type do not give: what it is for; for a method, what it returns or changes; a non-evident block says why and cites its rule (CC-10 AC 3).
**Where**: `crates/piperine-language/src/pom`
**Depends on**: T140
**Reuses**: the scan's doc flag
**Requirement**: CC-10
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The two directories have no row in the documentation allowance
- [x] No comment restates its line (the Verifier reads a sample)
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(language): comment the syntax and the object model`

---

### T142: Doc comments: `types/`

**What**: The same for `types/`.
**Where**: `crates/piperine-language/src/types`
**Depends on**: T141
**Reuses**: T141
**Requirement**: CC-10
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `types/` has no row in the documentation allowance
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(language): comment the type checker`

---

### T143: Doc comments: `elaboration/`; the crate denies missing docs

**What**: The same for `elaboration/`, `refusal` and the crate root; `#![deny(missing_docs)]` in `lib.rs`.
**Where**: `crates/piperine-language/src/elaboration`
**Depends on**: T142
**Reuses**: T141
**Requirement**: CC-10 (AC 1, AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `piperine-language` has no row in the documentation allowance and builds under `#![deny(missing_docs)]`
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(language): comment the elaboration and deny missing docs`

---

### Phase 23 tasks: B10 Words, back end

### T144: Doc comments: `piperine-ir`

**What**: The same for `piperine-ir` (139 methods, 32 types, 393 fields and variants at the inventory; `model/` first); `#![deny(missing_docs)]`.
**Where**: `crates/piperine-ir/src`
**Depends on**: T140
**Reuses**: the scan's doc flag
**Requirement**: CC-10
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the documentation allowance and denies missing docs
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(ir): comment the object model and deny missing docs`

---

### T145: Doc comments: abi, plan, project, numbers

**What**: The same for `piperine-abi` (the 89 role and flag constants of `raw/constants.rs` among them), `piperine-plan`, `piperine-project`; `#![deny(missing_docs)]` in each (`piperine-numbers` has it).
**Where**: `crates/piperine-abi/src`
**Depends on**: T144
**Reuses**: T144
**Requirement**: CC-10
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The four crates have no row in the documentation allowance and deny missing docs
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(abi): comment the contract and deny missing docs`

---

### T146: Doc comments: the three solver crates

**What**: The same for `piperine-analog-solver`, `piperine-digital-solver` and `piperine-solver` (whose `lib.rs` has no doc at all today); `#![deny(missing_docs)]` in each.
**Where**: `crates/piperine-solver/src`
**Depends on**: T145
**Reuses**: T144
**Requirement**: CC-10
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The three crates have no row in the documentation allowance and deny missing docs
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(solver): comment the solvers and deny missing docs`

---

### T147: Doc comments: transpile, interpreter, api, cli, parity, the support crates

**What**: The same for the remaining crates; `#![deny(missing_docs)]` in each.
**Where**: `crates/piperine-api/src`
**Depends on**: T146
**Reuses**: T144
**Requirement**: CC-10
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] No crate but `piperine-language` has a row in the documentation allowance; every crate denies missing docs
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(api): comment the host library and deny missing docs`

---

### Phase 24 tasks: B10 Structure words and the last guards

### T148: A comment cites a rule, not a feature

**What**: Replace each feature requirement id and task id in a doc comment by the spec rule (`§n`) where one exists (Q18); `MD-n` stays; an id with no spec rule is listed in `allowances/<crate>/requirement_tags.tsv` with the reason. Adds `no_feature_or_task_id_in_a_doc_comment`.
**Where**: `crates/piperine-repository-guards/tests/documentation.rs`
**Depends on**: T143, T147
**Reuses**: findings.md §1.3, last paragraph
**Requirement**: CC-10 (AC 3)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `no_feature_or_task_id_in_a_doc_comment` passes under `**Run documentation**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `docs: comments cite the spec rule in place of feature ids`

---

### T149: Every `lib.rs`: purpose, module map, data path

**What**: Each crate's `lib.rs` opens with its purpose in the macro flow (or the crates it supports), its module map and its data path (input type → stages → output type), and the entry point calls the stages in that order; the stale texts of `piperine-parity` and `piperine-ir` are corrected. Adds `every_crate_states_its_data_path_with_existing_types`; the `structure` allowances are deleted.
**Where**: `crates/piperine-repository-guards/tests/structure.rs`
**Depends on**: T148
**Reuses**: `piperine-transpile`'s and `piperine-plan`'s crate docs
**Requirement**: CC-01, CC-08 (AC 1)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `every_crate_states_its_purpose_and_module_map` and `every_crate_states_its_data_path_with_existing_types` pass under `**Run structure**` with no allowance
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `docs: every crate states its purpose, map and data path`

---

### T150: `ARCHITECTURE.md` and the Book's organization chapter

**What**: Write `ARCHITECTURE.md`: the whole path `.msl → POM → types → elaboration → IR → plan → transpile/interpreter → ABI → solver → api → cli` with the owner type of each step, the crates and their one purpose, the guards. The Book's "How Piperine is organized" and `CLAUDE.md`'s pipeline and crate table say the same names. Adds `the_architecture_document_names_every_step_and_owner`.
**Where**: `ARCHITECTURE.md`
**Depends on**: T149
**Reuses**: `CLAUDE.md` "Pipeline"
**Requirement**: CC-08 (AC 2)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `the_architecture_document_names_every_step_and_owner` passes under `**Run structure**`: every type the document names exists in the crate it says
- [x] `every_block_of_the_book_has_one_row` passes under `**Run book**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `docs: the architecture, one path with an owner per step`

---

### T151: The doc guard is strict

**What**: Delete the documentation allowances; `every_item_is_documented` holds for every private and public item outside test code.
**Where**: `crates/piperine-repository-guards/tests/documentation.rs`
**Depends on**: T150
**Reuses**: T7
**Requirement**: CC-10 (AC 1, AC 2)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `every_item_is_documented` and `every_crate_denies_missing_docs` pass under `**Run documentation**` with no allowance
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(guards): every item carries a doc comment`

---

### Phase 25 tasks: B11 Close

### T152: The allowances hold only the language's exceptions

**What**: Every allowance file is gone or holds only what the spec's edge cases name (`main`, the `extern "C"` functions, generated-code `#[allow]` strings, requirement tags with no spec rule); every worklist row has a verdict; `owners.tsv` matches the tree.
**Where**: `crates/piperine-repository-guards/allowances`
**Depends on**: T151
**Reuses**: T6, T8
**Requirement**: CC-04, CC-06, CC-07
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `no_free_function_outside_the_language_exceptions`, `an_inherent_impl_lives_with_its_type`, `every_owner_of_the_design_exists_and_has_its_methods`, `no_allow_hides_a_design_problem` pass under `**Run ownership**`
- [x] The four `worklists` tests pass with no open row
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(guards): the allowances are the language's exceptions`

---

### T153: The numbers after

**What**: Write `suite-report.md` `## After` the way T8 took `## Before` (the census and the run seconds per crate, measured in the one full-suite run of T155), with the difference per crate; add `the_suite_report_has_before_and_after`.
**Where**: `.specs/features/code-clarity/suite-report.md`
**Depends on**: T152
**Reuses**: T8
**Requirement**: CC-12 (AC 6)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `the_suite_report_has_before_and_after` passes under `**Run suite**`: both tables, the same rows, test count, target count and run time
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `docs(specs): the suite before and after code-clarity`

---

### T154: Tracking files say what is true

**What**: `CLAUDE.md` and `AGENTS.md` (crates, pipeline, tests, the guards crate, gate commands), `ROADMAP.md` (code-clarity closed; `spec-closure` receives the refusal table, S9 and the items logged on this file's Handoff), `GAPS.md` (rows this feature closed leave), `.specs/STATE.md` Handoff, spec.md's traceability table (12 requirements, each mapped to its tasks).
**Where**: `CLAUDE.md`
**Depends on**: T153
**Reuses**: -
**Requirement**: CC-01
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `cargo test -p piperine-repository-guards` passes (the structural tracking guards among them)
- [x] spec.md's coverage line reads 12 total, 12 mapped
- [x] Gate check passes: Build

**Tests**: none
**Gate**: build

**Commit**: `docs: tracking files after code-clarity`

---

## Checks` |

---

## Execution Plan

Phases are numbered so that every dependency points to a lower number. Phases of different lanes that share no dependency run at the same time (design.md "Lanes"); tasks within a phase execute in order.

| Wave | Lane T | Lane F | Lane K |
| ---- | ------ | ------ | ------ |
| 0 | | Phase 1 (single) | |
| 1 | Phase 2 | Phase 3 | Phase 4 |
| 2 | Phase 5 | Phases 6, 7 | Phase 8 |
| 3 | Phase 9 | Phase 10 | Phase 11 |
| 4 | Phase 12 | Phase 13 | |
| 5 | | Phase 14 (single), then Phases 15, 16 | Phase 17 (after Phase 14) |
| 6 | | Phase 18 (single), then Phase 19 | Phase 20 (after Phase 18) |
| 7 | | Phase 21 (single), then Phase 22 | Phase 23 (after Phase 21) |
| 8 | | Phases 24, 25 (single) | |

### Phase 1: B0 Ground: the language server leaves, the guards arrive

Runs in single lane.

```
T1 → T2 → T3 → T4 → T5 → T6 → T7 → T8
```

### Phase 2: B1 Lean tests I: prose pins, dead guards, uncited duplicates

Runs in lane T. Starts after T8.

```
T9 → T10 → T11 → T12 → T13 → T14
```

### Phase 3: B4 Refusals have an owner

Runs in lane F. Starts after T8.

```
T15 → T16 → T17 → T18 → T19 → T20 → T21 → T22
```

### Phase 4: B3 Small defects of structure, back end

Runs in lane K. Starts after T8.

```
T23 → T24 → T25 → T26 → T27 → T28 → T29 → T30 → T31 → T32
```

### Phase 5: B2a Device fixtures and the back-end merges

Runs in lane T. Starts after T14.

```
T33 → T34 → T35 → T36 → T37 → T38 → T39 → T40
```

### Phase 6: B6a Owners in `msl/`: lexer, printer, parser

Runs in lane F. Starts after T22.

```
T41 → T42 → T43 → T44 → T45 → T46
```

### Phase 7: B6a Owners in `pom/`, and the front end's small defects

Runs in lane F. Starts after T46.

```
T47 → T48 → T49 → T50 → T51 → T52
```

### Phase 8: B5a Owners in ir, plan, transpile, interp, project, api

Runs in lane K. Starts after T32.

```
T53 → T54 → T55 → T56 → T57 → T58 → T59 → T60 → T61 → T62
```

### Phase 9: B2b IR fixtures, one compile cache, more merges

Runs in lane T. Starts after T40, T62.

```
T63 → T64 → T65 → T66 → T67 → T68
```

### Phase 10: B6b `Checker` split, `types/` regrouped

Runs in lane F. Starts after T52.

```
T69 → T70 → T71 → T72 → T73 → T74 → T75 → T76
```

### Phase 11: B5b Owners in abi, analog-solver, digital-solver, solver

Runs in lane K. Starts after T40, T62.

```
T77 → T78 → T79 → T80 → T81 → T82 → T83 → T84 → T85
```

### Phase 12: B11a The remaining merges

Runs in lane T. Starts after T68.

```
T86 → T87 → T88 → T89 → T90 → T91
```

### Phase 13: B6c `Elaboration` split, `elab/` regrouped

Runs in lane F. Starts after T76.

```
T92 → T93 → T94 → T95 → T96 → T97 → T98 → T99
```

### Phase 14: CC-11 ground: how the compiler finds a `std` item

Runs in single lane. Starts after T91, T99.

```
T100 → T101 → T102
```

### Phase 15: B7 Declare what exists I: traits, core, carriers

Runs in lane F. Starts after T102.

```
T103 → T104 → T105 → T106 → T107 → T108 → T109
```

### Phase 16: B7 II with B8 (b), (c): `Range`, `Iterator`, `Option`, the method catalogue

Runs in lane F. Starts after T109.

```
T110 → T111 → T112 → T113 → T114
```

### Phase 17: B8 (a) Named variadic, `emit`, the reserved streams, `include_str`

Runs in lane K. Starts after T102.

```
T115 → T116 → T117 → T118 → T119 → T120 → T121 → T122 → T123
```

### Phase 18: B9 Names: glossary, one module layout, the IR

Runs in single lane. Starts after T85, T114, T123.

```
T124 → T125 → T126
```

### Phase 19: B9 Names, front end

Runs in lane F. Starts after T126.

```
T127 → T128 → T129 → T130 → T131
```

### Phase 20: B9 Names, back end

Runs in lane K. Starts after T126.

```
T132 → T133 → T134 → T135 → T136
```

### Phase 21: B9 Modules and crates

Runs in single lane. Starts after T131, T136.

```
T137 → T138 → T139 → T140
```

### Phase 22: B10 Words, front end

Runs in lane F. Starts after T140.

```
T141 → T142 → T143
```

### Phase 23: B10 Words, back end

Runs in lane K. Starts after T140.

```
T144 → T145 → T146 → T147
```

### Phase 24: B10 Structure words and the last guards

Runs in single lane. Starts after T143, T147.

```
T148 → T149 → T150 → T151
```

### Phase 25: B11 Close

Runs in single lane. Starts after T151.

```
T152 → T153 → T154 → T155
```

---

## Task Breakdown

### Phase 1 tasks: B0 Ground: the language server leaves, the guards arrive

### T1: Contract: the base, the decision, the numbers

**What**: Check that `main` holds `generics` phase E and that no other feature is landing code (spec Assumption 2); append the next free `MD-n` to `.specs/STATE.md` with the standing rules design.md "Project-level decision" lists; record on the Handoff the base commit and that design.md's five questions are answered (spec Assumptions 13 to 17).
**Where**: `.specs/STATE.md`
**Depends on**: None
**Reuses**: design.md "Tech Decisions"
**Requirement**: CC-09
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] The `MD-n` entry exists and names: the guards crate and its allowances, test support as dev-only crates, one module layout, `LanguageItems`, `Refusal`, MD-28 amended
- [x] The Handoff names the base commit and the five answers

**Tests**: none
**Gate**: build

**Commit**: `docs(specs): code-clarity decision and base`

---

### T2: The language server and the Verilog-AMS extension leave the tree

**What**: Delete `crates/piperine-lang-server` and `editors/vscode` (Q1); remove the crate from `members`; update `CLAUDE.md`, `AGENTS.md`, `README.md`, `GAPS.md` (B3, H13) and `ROADMAP.md` (the `lang-server` feature rebuilds on the POM's reflection); rewrite this file's `**Build**` line to `cargo build --workspace --all-targets …` with no `--exclude`.
**Where**: `Cargo.toml`
**Depends on**: T1
**Reuses**: findings.md §4.3
**Requirement**: CC-03
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `cargo build --workspace --all-targets` prints no warning and no error
- [x] No file of the tree names `piperine-lang-server` or `editors/vscode` outside `.specs/` and `ROADMAP.md`'s `lang-server` row
- [x] `CLAUDE.md` no longer says "never `--workspace` bare"
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `chore: remove the language server and the vscode extension`

---

### T3: The guards crate and the scan

**What**: Create the test-only crate `piperine-repository-guards` with `SourceTree` and `ItemScan` (design.md Components): one `ScannedItem` per file, module, type, field, variant, `impl`, method, free `fn`, nested `fn`, lint attribute and `unwrap`/`expect` call, with file, line, length, doc flag and product-or-test, following `#[cfg(test)] mod x;` and `#[path]` declarations to the file they reach.
**Where**: `crates/piperine-repository-guards/src/item_scan.rs`
**Depends on**: T2
**Reuses**: findings.md Appendix G
**Requirement**: CC-04
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] Unit tests over source strings hold each rule of findings.md Appendix G: a free `fn`, a nested `fn`, `main`, an `extern "C"` function, a `#[test]`, a method of a trait `impl`, a `#[cfg(test)]` inline module, a `#[cfg(test)] mod x;` file, a `#[path]` include, a closure of 15 lines, a documented and an undocumented item
- [x] The crate has no in-tree dependency and `#![deny(missing_docs)]`
- [x] Gate check passes: Quick

**Tests**: unit
**Gate**: quick

**Commit**: `test(guards): the repository scan as a test-only crate`

---

### T4: `ProofLedger`, the `repoint` binary and the ledger guard

**What**: Add `ProofLedger` (design.md Components): it reads every `Run` line, lone `Proof:` command and proof row of `.specs/features/*/{tasks,checks}*.md` and every `covered_by` of `tests/book/inventory.tsv`, applies a map of `move`, `rename-crate`, `replace` and `retire` rows, and is driven by `cargo run -p piperine-repository-guards --bin repoint -- <map.tsv>`; write `data/parity_oracles.tsv` from the base; add the target `proof_ledger`. Rows that are dangling at the base go to `allowances/proof_ledger.tsv` with their feature.
**Where**: `crates/piperine-repository-guards/src/proof_ledger.rs`
**Depends on**: T3
**Reuses**: the skill's `check_proofs.py` matching rule (design.md fact 1)
**Requirement**: CC-12 (AC 5)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `every_proof_names_a_test_that_exists`, `every_inventory_row_names_a_test_that_exists`, `every_retired_check_is_recorded` and `the_parity_oracles_are_not_reduced` pass under `**Run ledger**`
- [x] Unit tests apply one row of each kind to a fixture feature folder and compare the rewritten files byte for byte
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(guards): the proof ledger and its repoint binary`

---

### T5: The workspace guards move to the guards crate

**What**: Move `crates/piperine-solver/tests/{workspace_shape,crate_boundaries}.rs` and `crates/piperine-lang/tests/suite_hygiene.rs` into the guards crate as the targets `boundaries` and `suite`, their free helpers as methods of `SourceTree` (M7); re-point with `repoints/T5.tsv`; rewrite this file's `**Build**` line to run `cargo test -p piperine-repository-guards --test suite`.
**Where**: `crates/piperine-repository-guards/tests/suite.rs`
**Depends on**: T4
**Reuses**: the three moved targets
**Requirement**: CC-03
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `the_dependency_graph_is_the_documented_one` passes under `**Run boundaries**` and encodes the arrows of `CLAUDE.md` "Pipeline"
- [x] Every moved test keeps its name and passes; the hygiene walk now reaches `tests/support/` (the file-scope suppression of `transpile/tests/support/compiled.rs:4` is fixed, not exempted)
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(guards): workspace guards live in the guards crate`

---

### T6: Ratchet guards: owners and structure

**What**: Add `Allowance` and the targets `ownership` and `structure`, each test reading one allowance file per crate seeded by the scan: free functions, free helpers in test code, inherent `impl` blocks away from their type, `#[allow]` attributes, the owner table of design.md (`data/owners.tsv`), crate docs, module names.
**Where**: `crates/piperine-repository-guards/tests/ownership.rs`
**Depends on**: T5
**Reuses**: T3's scan
**Requirement**: CC-04, CC-02, CC-01
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `no_free_function_outside_the_language_exceptions`, `no_free_helper_function_in_test_code`, `an_inherent_impl_lives_with_its_type`, `every_owner_of_the_design_exists_and_has_its_methods` and `no_allow_hides_a_design_problem` pass under `**Run ownership**`
- [x] `every_crate_states_its_purpose_and_module_map` and `no_module_is_named_for_no_concern` pass under `**Run structure**`
- [x] Each fails on a violation its allowance does not list and on a listed row that no longer exists (a unit test of `Allowance` proves both)
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(guards): ratchet guards for owners and structure`

---

### T7: Ratchet guards: names and doc comments

**What**: Add `Glossary` and `Dictionary` (`data/glossary.tsv` from findings.md §1.3 (a) with `eval`, `spec` and `param`, Q2) and the targets `naming` and `documentation`, with per-crate allowances seeded by the scan.
**Where**: `crates/piperine-repository-guards/tests/naming.rs`
**Depends on**: T6
**Reuses**: T6's `Allowance`
**Requirement**: CC-05, CC-10
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `every_declared_name_is_words_or_glossary` and `no_bare_type_name_is_declared_twice` pass under `**Run naming**`
- [x] `every_item_is_documented` and `every_crate_denies_missing_docs` pass under `**Run documentation**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(guards): ratchet guards for names and doc comments`

---

### T8: The numbers before: the suite report and the worklists

**What**: Add `SuiteCensus` and `Worklist`; write `.specs/features/code-clarity/suite-report.md` section `## Before` (targets and tests per crate from the census; run seconds per crate, one serial pass with ngspice, the before values taken from findings.md §3.1 at the inventory base, 2 202 s in all; no build time); seed `worklists/{long_functions,single_implementor_traits,test_only_items,duplicate_tests}.tsv` from the scan with no verdict yet (allowance: all rows open); add the targets `worklists` and the test `no_crate_has_more_targets_than_its_plan` (the plan starts at today's counts).
**Where**: `crates/piperine-repository-guards/tests/worklists.rs`
**Depends on**: T7
**Reuses**: findings.md §3.1, Appendix B
**Requirement**: CC-12 (AC 1, AC 6)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `suite-report.md` `## Before` holds the census columns re-taken at this commit and the `Run s` column from findings.md §3.1 (no build time column)
- [x] `every_long_function_of_the_inventory_has_a_verdict`, `every_single_implementor_trait_is_removed_or_justified`, `every_test_only_item_has_a_verdict` and `every_duplicate_of_the_inventory_has_a_verdict` pass under `**Run worklists**` (open rows are allowance rows)
- [x] `no_crate_has_more_targets_than_its_plan` passes under `**Run suite**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(guards): the suite census, the worklists and the before report`

---

### Phase 2 tasks: B1 Lean tests I: prose pins, dead guards, uncited duplicates

### T9: Guards against a retired architecture leave

**What**: Remove `crates/piperine-solver/tests/removed_surface.rs` (12 tests), the rows of `workspace_shape` about retired crates (7) and the hygiene tests `phdl_corpus_does_not_grow`, `lrm_covers_declarations_are_well_formed`, `no_dead_architecture_identifiers` with their helpers (P3); `repoints/T9.tsv` retires each cited row.
**Where**: `crates/piperine-repository-guards/tests/suite.rs`
**Depends on**: T8
**Reuses**: findings.md §3.4 P3
**Requirement**: CC-12 (AC 2)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] No test is named for a retired crate, PHDL or the Verilog-AMS front end
- [x] `every_retired_check_is_recorded` passes under `**Run ledger**`
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test: remove guards against a retired architecture`

---

### T10: Tracking-file pins leave `docs.rs`

**What**: Remove from `crates/piperine-cli/tests/docs.rs` the tests that pin a sentence of `GAPS.md`, `ROADMAP.md`, `.specs/STATE.md` or `CLAUDE.md` (51 of 60, P1); move the structural ones (`gaps_section_10_lists_exactly_the_owned_codes`, `the_roadmap_is_forward_looking`, the buck README's command lines) to the guards target `suite`; `repoints/T10.tsv` retires or moves each cited row; `GAPS.md` drops the note that its numbering is frozen for this target.
**Where**: `crates/piperine-cli/tests/docs.rs`
**Depends on**: T9
**Reuses**: findings.md §3.4 P1; Q13
**Requirement**: CC-12 (AC 2, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] `crates/piperine-cli/tests/docs.rs` is gone; the kept tests pass under `**Run suite**` with their names
- [x] Each removed test has a `retired.tsv` row naming the feature and check that cited it
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test: remove pins on the wording of tracking files`

---

### T11: Wording pins leave `spec_text.rs`

**What**: Remove from `crates/piperine-lang/tests/spec_text.rs` the tests that assert the wording of `docs/spec/*.md` (P2); keep the structural guards (every error code defined once, every method called in a fence is catalogued, the construct count, the file map) as the target `spec_structure`; `repoints/T11.tsv` retires or moves each cited row.
**Where**: `crates/piperine-lang/tests/spec_structure.rs`
**Depends on**: T10
**Reuses**: findings.md §3.4 P2
**Requirement**: CC-12 (AC 2, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] `spec_text.rs` is gone; `spec_structure` opens with a `//!` header and its tests keep their names
- [x] No remaining test asserts `contains(..)` on a sentence of the spec (reviewed in the commit body: the list of kept tests and why each is structural)
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(lang): keep the spec's structural guards, drop wording pins`

---

### T12: Uncited tests of the solver crates

**What**: For each `#[test]` of `piperine-solver`, `piperine-analog-solver` and `piperine-digital-solver` that no proof, task, inventory row or Book claim cites (126, findings.md §3.6): remove it when another test asserts the same rule on the same input (name the survivor in `worklists/duplicate_tests.tsv`), keep it otherwise with verdict `kept: <the rule it alone proves>`.
**Where**: `crates/piperine-repository-guards/worklists/duplicate_tests.tsv`
**Depends on**: T11
**Reuses**: findings.md §3.6
**Requirement**: CC-12 (AC 2)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] Every uncited test of the three crates has a verdict
- [x] No removed test was the only assertion of its rule (the commit body lists each removal with its survivor)
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(solver): remove uncited tests that duplicate another`

---

### T13: Uncited tests of the other crates

**What**: The same for the 207 uncited tests of lang, parity, api, transpile, root, interp, ir, cli, abi and plan.
**Where**: `crates/piperine-repository-guards/worklists/duplicate_tests.tsv`
**Depends on**: T12
**Reuses**: findings.md §3.6
**Requirement**: CC-12 (AC 2)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] Every uncited test of these crates has a verdict
- [x] The commit body lists each removal with its survivor
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test: remove uncited tests that duplicate another`

---

### T14: Test names defined in more than one target

**What**: Give each of the 57 names of findings.md Appendix E (140 definitions) a verdict: `removed` with a `replace` row in `repoints/T14.tsv` when two definitions assert the same thing, `kept: <what differs>` otherwise. The parity oracles and `tests/scenarios.rs` are `kept` (Q9).
**Where**: `crates/piperine-repository-guards/worklists/duplicate_tests.tsv`
**Depends on**: T13
**Reuses**: findings.md §3.3 T5, Appendix E
**Requirement**: CC-12 (AC 2, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] `every_duplicate_of_the_inventory_has_a_verdict` passes under `**Run worklists**` with no open row
- [x] `the_parity_oracles_are_not_reduced` passes under `**Run ledger**`
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test: one definition per duplicated test name`

---

### Phase 3 tasks: B4 Refusals have an owner

### T15: `Refusal`: one place words `P0001`

**What**: Add `Refusal`, `RefusedForm`, `RefusalRow`, `RefusalOwner` (design.md Components) with `RefusedForm` holding one variant, `Text`, that carries today's free text; `Checker::unsupported` and `Elaboration::unsupported` build a `Refusal` and report `Refusal::diagnostic()`; `ConstFault::Unsupported` becomes `ConstFault::Refused(Refusal)` and `elab/diagnose.rs` places it. No message changes.
**Where**: `crates/piperine-lang/src/refusal.rs`
**Depends on**: T8
**Reuses**: `elab/unlowered.rs`
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `p0001_is_worded_in_one_place` passes under `**Run refusals**`: the literal `"P0001"` is in one file of `src/`
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(lang): one owner words every unsupported form`

---

### T16: `P0001` no longer names a milestone

**What**: Change the label of `Refusal::diagnostic` from "… is outside the M1 subset" to "not supported yet" (Q12); `GAPS.md` §4.8 drops its row; the comments that say "the M1 subset" in `src/` say what the code does.
**Where**: `crates/piperine-lang/src/refusal.rs`
**Depends on**: T15
**Reuses**: spec Assumption 8
**Requirement**: CC-09, CC-10 (AC 4)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `p0001_does_not_name_a_milestone` passes under `**Run refusals**`
- [x] No non-test file says "M1 subset"
- [x] A test that pinned the old label is re-pinned exactly, named in the commit body
- [x] Gate check passes: Quick, and `cargo test -p piperine-cli -p piperine-api`

**Tests**: integration
**Gate**: quick

**Commit**: `fix(lang): drop the milestone name from the unsupported-form text`

---

### T17: The checker's refused forms are named

**What**: Each of the 98 refusal sites of `types/` raises a `RefusedForm` variant of its family in place of text; the row's `text` is the message's bytes.
**Where**: `crates/piperine-lang/src/types`
**Depends on**: T16
**Reuses**: T15
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `Refusal` of `types/` is built from `RefusedForm::Text`
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(types): name each refused form`

---

### T18: The value and function lowering's refused forms are named

**What**: The same for the refusal sites of `elab/` that lower values, patterns, aggregates, iterators, closures, methods and functions.
**Where**: `crates/piperine-lang/src/elab`
**Depends on**: T17
**Reuses**: T15
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `Refusal` raised by these files is built from `RefusedForm::Text` (the commit body lists the files)
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(elab): name the refused value forms`

---

### T19: The analog, digital and structure lowering's refused forms are named

**What**: The same for the remaining refusal sites of `elab/` outside `consts/`.
**Where**: `crates/piperine-lang/src/elab`
**Depends on**: T18
**Reuses**: T15
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No file of `elab/` outside `consts/` builds a `Refusal` from `RefusedForm::Text`
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(elab): name the refused hardware forms`

---

### T20: The constant evaluator's refused forms are named

**What**: The same for the 120 `ConstFault::Refused` sites of `elab/consts*`; `RefusedForm::Text` is deleted.
**Where**: `crates/piperine-lang/src/elab/consts`
**Depends on**: T19
**Reuses**: T15
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `RefusedForm` has no `Text` variant
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(elab): name the refused constant forms`

---

### T21: One method per repeated refusal

**What**: Each of the 25 messages raised from more than one site (68 sites, R3) is one named variant whose words live in one row of the refusal table, and each site builds that variant directly (coordinator decision, user AFK, pending review: the first attempt's one pass-through method per form, `refusal/repeated.rs`, was removed as indirection); the elaborator's copy of the two forms the checker refuses first (R4: `expect` with a non-literal message, a name as a pattern) becomes an internal guard `P0004`; `types/unsupported.rs` and `elab/unlowered.rs` fold into the table (R7).
**Where**: `crates/piperine-lang/src/refusal/forms.rs`
**Depends on**: T20
**Reuses**: findings.md §6 R3, R4, R7
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] A form's words are defined in exactly one row and each repeated form is one named variant, not one message per site: `each_form_words_live_in_one_row` passes under `**Run refusals**` (coordinator decision while the user is AFK, pending review: the per-form pass-through methods of the first attempt were removed as indirection)
- [x] `types/unsupported.rs` and `elab/unlowered.rs` are gone: `the_catch_all_refusal_files_are_gone` passes under `**Run refusals**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(lang): one method raises each repeated refusal`

---

### T22: The refusal table and its guard

**What**: Every `RefusedForm` has a `RefusalRow` with its owner: `Gap(id)` where a site already cites a `GAPS.md` row, `Unswept` otherwise; write `tests/support/unswept_count.txt`; `ROADMAP.md`'s `spec-closure` row gains "fills the refusal table (`refusal/forms.rs`), ends with no `Unswept`".
**Where**: `crates/piperine-lang/tests/refusals.rs`
**Depends on**: T21
**Reuses**: `tests/support/code_owners.tsv`
**Requirement**: CC-07
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `every_refused_form_has_a_row`, `every_gap_owner_names_a_gaps_row` and `the_unswept_count_only_shrinks` pass under `**Run refusals**`
- [x] `ROADMAP.md` hands the sweep to `spec-closure`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(lang): the refusal table has an owner per form`

---

### Phase 4 tasks: B3 Small defects of structure, back end

### T23: A circuit of devices always has its binding

**What**: Replace `CircuitInstance.abi: Option<Bound>` by the type that cannot be unbound (the empty circuit of `CircuitInstance::new` becomes its own constructor's type or holds an empty `Bound`), removing the 28 `.expect("a circuit of devices…")` (A2).
**Where**: `crates/piperine-solver/src/core/circuit.rs`
**Depends on**: T8
**Reuses**: findings.md §1.6 A2
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] No `expect` on the binding remains in `analyses/` or `core/circuit.rs`
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): a circuit of devices cannot be unbound`

**Notes**: one call changed in a test, because `CircuitInstance::from_netlist` (`pub(crate)`) now takes the binding: `sp.rs` `zero_ports_fails_loud` builds its empty circuit through `CircuitBuilder::new(..).build()`; its assertion is unchanged.

---

### T24: A NaN pole and an empty shoot are errors, not panics

**What**: `pz.rs:250` (`partial_cmp(..).unwrap()`) and `pss.rs:234,236,278,369` (`.last().unwrap()`) return the solver's `Error` with its `SolverDomain`.
**Where**: `crates/piperine-solver/src/analyses`
**Depends on**: T23
**Reuses**: findings.md §1.9
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] A test per site drives the input that panicked and reads the error (two new tests in the crate's analyses target: `a_matrix_with_an_infinite_entry_is_refused` in `pz.rs`, `a_result_with_no_step_has_no_final_step_error` in `tests/pss.rs` (the reader's claim: a shot always records its first step, so the shooting cannot be driven to it))
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `fix(solver): return an error for a NaN pole and an empty shoot`

---

### T25: The analog solver's invariants are types or errors

**What**: Each of the 23 `unwrap`/`expect` of `piperine-analog-solver` (`math/newton_raphson.rs`, `netlist.rs`, `tolerances.rs`, `device/{plan,assembly,flow,watch}.rs`) becomes the type that makes the case impossible, or the crate's `Error`.
**Where**: `crates/piperine-analog-solver/src`
**Depends on**: T24
**Reuses**: findings.md Appendix D
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `grep -rE 'unwrap\(\)|expect\(' crates/piperine-analog-solver/src` finds nothing outside `#[cfg(test)]`
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(analog-solver): no unwrap on a validated shape`

---

### T26: An `Ir` built by a host is refused, not panicked on

**What**: The 9 `panic!("…; check() refuses it")` of `piperine-plan`, the 2 of `piperine-transpile` and the 7 out-of-range panics of `ir/src/build.rs` return the crate's error; `ir::Checker::expect` is renamed (it reads as a panic and is not one).
**Where**: `crates/piperine-plan/src`
**Depends on**: T25
**Reuses**: findings.md §1.9
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] A test per crate builds the offending `Ir` through `IrBuilder` and reads the error: `an_own_terminal_on_a_branch_is_a_plan_error_not_a_panic` (`piperine-plan`, `tests/structure_shape.rs`), `a_probe_on_an_own_terminal_has_no_text_not_a_panic` (`piperine-transpile`, `print/analog.rs`) and `a_branch_on_an_own_terminal_is_labelled_not_a_panic` (`print/contribution.rs`); a checked `Ir` cannot reach those two print sites, so the tests hand the printer the terminal
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

- [ ] (6 of the 7 done in T55; the 7th, `IrBuilder::body_data`, is owned by T96 — coordinator decision, user AFK, pending review) the out-of-range panics of `ir/src/build.rs` return the builder's error

**Commit**: `fix(plan): refuse an unchecked ir with an error`

**Deferred (partly, to T55)**: the 7 out-of-range panics of `ir/src/build.rs` stay: `resolve_net`, `bind_nets`, `bind_reached_node`, `bind_reached_net` have 5 callers in `piperine-lang/src/elab/` (lane F's paths) and about 40 in tests; changing them to `Result` needs both. They are a builder-misuse panic (a handle of another builder), not a user-input path. Reported to the coordinator.

---

### T27: A trace sink replaces the debug prints

**What**: The `eprintln!` behind trace flags (`analog-solver/src/convergence.rs:543,569,625`, `solver/src/analyses/transient.rs:1756`) write to a `Trace` sink owned by `Policy` (A8); the unit test that greps its own source (`solver/src/analyses/tf.rs:455-500`, P4) leaves with a `retire` row.
**Where**: `crates/piperine-analog-solver/src/convergence.rs`
**Depends on**: T26
**Reuses**: findings.md §1.6 A8
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] No `eprintln!` in `src/` of the two crates; the trace a flag printed is the same bytes through the sink (one test: `a_trace_line_reaches_the_sink_with_the_bytes_the_flag_printed`)
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `refactor(solver): a trace sink owned by the policy`

---

### T28: `lib.rs` declares, it does not define

**What**: Move `Interpreter` and `Rejected` out of `crates/piperine-interp/src/lib.rs` (238 lines) and `Transpiler` out of `crates/piperine-transpile/src/lib.rs` (152) into modules named for them; each `lib.rs` keeps its doc, `mod` and `pub use` (A9).
**Where**: `crates/piperine-transpile/src/lib.rs`
**Depends on**: T27
**Reuses**: findings.md §1.6 A9
**Requirement**: CC-02
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] Both `lib.rs` hold no `struct`, `enum`, `impl` or `fn`; every public path is unchanged
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(transpile): lib.rs holds the map, modules hold the code`

---

### T29: One owner per rule written twice

**What**: The fatal-record rule lives in `piperine-api`'s `Verdict` and `cli/src/commands/run.rs:79` reads it; `Backend` is declared once (`piperine-api`) and `piperine-parity` uses it; the ground name is one `GroundName` of `piperine-solver` that `api/src/noise.rs:69` uses, and it accepts `gnd` only (S21, deferred to the user, see Deferred below: stop and report if a corpus, example or test uses `GND`, `vss` or `VSS` as ground). Adds `no_type_of_the_inventory_is_defined_in_two_crates` over the names of findings.md A4 and A6.
**Where**: `crates/piperine-api/src/verdict.rs`
**Depends on**: T28
**Reuses**: findings.md §1.6 A4, §2.2 S21
**Requirement**: CC-03
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `no_type_of_the_inventory_is_defined_in_two_crates` passes under `**Run boundaries**` (the rows T51 and T52 close are allowance rows)
- [x] Gate check passes: Quick, and `cargo test -p piperine-cli -p piperine-parity`

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(api): one owner for the verdict, backend and ground rules`

**Deferred**: S21 (the `GND`, `vss` and `VSS` aliases) is deferred to the user: the ground net's public label is `GND` (`core/net.rs`), so removing the alias changes host behaviour. `GroundName` accepts the four names again and `edge_gnd_name_routes_to_ground` keeps its original assertion. (Coordinator decision, user AFK, pending review.)

**S21 decided by the user, 2026-11-27**: "Sim... um gnd só!". The ground reference stays (the solver needs the circuit's zero) and is spelled `gnd` only: the ground net's printed label becomes `gnd`, and `GND`, `vss`, `VSS` stop naming ground and are refused with an error that names the one spelling (never silently a new node). Owned by T83.

---

### T30: Dead items leave; test-only items say whom they serve

**What**: Remove the 12 never-referenced `pub` items of findings.md §4.1; give each of the 78 test-only `pub` items of §4.2 that sits in the back-end crates a verdict in `worklists/test_only_items.tsv`: `kept: <the host it serves>` with a doc comment saying so, or `removed` with its test (a `retire` or `replace` row).
**Where**: `crates/piperine-repository-guards/worklists/test_only_items.tsv`
**Depends on**: T29
**Reuses**: findings.md §4.1, §4.2
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The 8 back-end items of the 12 are gone and the workspace builds
- [x] The other 4 (`round_integer`, `GenericParam::default_type`, `Ty::has_repr`, `DeferReason::InferredGenerics`) are removed by T51, T50, T49 and T48 (their Done-when lines)
- [x] Every back-end row of the worklist has a verdict
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `refactor: remove dead public items`

---

### T31: Recorded deviations are closed

**What**: For each of the 9 `SPEC_DEVIATION` comments (M5: `solver/src/analyses/adapters.rs:8`, `analog-solver/src/device/assembly.rs:222,393,415,477`, `solver/src/analyses/transient.rs:1433,1564`, and the two of `lang/src/pom` handed to T49): move the code to where the feature's design put it, or amend that design's text with the reason; delete the comment.
**Where**: `crates/piperine-solver/src/analyses/adapters.rs`
**Depends on**: T30
**Reuses**: findings.md §1.10 M5
**Requirement**: CC-02
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] No `SPEC_DEVIATION` in the back-end crates; each closure is named in the commit body with the design file it touched
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): close the recorded structure deviations`

---

### T32: A trait with one implementor earns its place or leaves

**What**: Give each of the 13 traits of findings.md A3 a verdict in `worklists/single_implementor_traits.tsv`: remove the linear-algebra layer over `faer` (`LinearSystem`, `SymbolicMatrix`, `SymbolicLinearSystem`, `FaerToNdarray`), `InitialValueApplyExt`, `Limbs`, `ElementSource`, `Factory`, `NetRead`, `StepperStrategy` and `HomotopyDriver` where the trait simplifies nothing; keep `DiscreteSide` (the protocol's seam) and the parser's `In` alias with the reason written on the trait.
**Where**: `crates/piperine-repository-guards/worklists/single_implementor_traits.tsv`
**Depends on**: T31
**Reuses**: findings.md §1.6 A3
**Requirement**: CC-07
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `every_single_implementor_trait_is_removed_or_justified` passes under `**Run worklists**`
- [x] no open row: `lang::In` (T43) and `numbers::Limbs` (T51) are closed by their Done-when lines
- [x] Gate check passes: Quick for abi, numbers, analog-solver and solver

**Tests**: integration
**Gate**: quick

**Commit**: `refactor: remove traits with one implementor and no use`

**Deferred**: rows `lang::In` and `numbers::Limbs` stay open until T43 and T51 (outside lane K's paths). `LinearSystem`, `SymbolicMatrix` and `SymbolicLinearSystem` are removed (fix round 1: `NewtonRaphsonSolver` has no backend parameter; its methods are inherent on `FaerSparseLinearSystem` and `FaerSymbolicMatrix`; test edits: the import at `tests/support/system.rs`, the `Solver` alias there, three ascriptions in `faer.rs`'s unit tests). `NetRead` is kept: `DiscreteSide` has an associated `Mark` and is not object safe.

---

### Phase 5 tasks: B2a Device fixtures and the back-end merges

### T33: `Device::react` has a default

**What**: Give `Device::react` the default body `Ok(Flow::Continue)` (A1, Q8); the `#[repr(C)]` contract and the thunks are unchanged.
**Where**: `crates/piperine-abi/src/device.rs`
**Depends on**: T14
**Reuses**: findings.md §1.6 A1
**Requirement**: CC-07
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] A test implements `Device` with `eval` only and its `react` thunk returns `Continue`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `feat(abi): a default react for a device with no reaction`

---

### T34: The device fixtures crate

**What**: Create the dev-only crate `piperine-device-fixtures`: the hand-written ABI devices as types whose methods are today's helpers, from `abi/tests/support/examples.rs`, `analog-solver/tests/support/devices.rs`, `digital-solver/tests/support/devices.rs`, `solver/tests/helpers/{abi_devices,abi_mixed,partials}.rs` and `solver/src/analyses/test_devices.rs` (M6: `R`, `C`, `L` become `Resistor`, `Capacitor`, `Inductor`), each device once, analog-only ones with no `react`. Adds `no_test_support_is_shared_by_path` and `no_allow_in_test_code` to `suite` (ratchets).
**Where**: `crates/piperine-device-fixtures/src/lib.rs`
**Depends on**: T33
**Reuses**: root `tests/` fixture types
**Requirement**: CC-12 (AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The crate builds with `#![deny(missing_docs)]`, no free function and one `PartialsCheck` over every device (`its_devices_pass_the_partials_verifier`, once)
- [x] `no_test_support_is_shared_by_path` and `no_allow_in_test_code` pass under `**Run suite**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test: hand-written devices as one fixtures crate`

---

### T35: `piperine-abi` tests: 11 targets become 2

**What**: Merge into `contract` and `thunks`, one `mod` per former target, on the fixtures crate; `repoints/T35.tsv`.
**Where**: `crates/piperine-abi/tests`
**Depends on**: T34
**Reuses**: T34
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 2 targets, each with a `//!` header; every test keeps its name; no `#[path]`, no `#[allow]`, no free helper
- [x] `no_crate_has_more_targets_than_its_plan` passes with the plan lowered to 2
- [x] Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(abi): two targets on the device fixtures`

---

### T36: `piperine-analog-solver` tests: 13 targets become 3

**What**: Merge into `assembly`, `numerics`, `boundary` on the fixtures crate; `repoints/T36.tsv`.
**Where**: `crates/piperine-analog-solver/tests`
**Depends on**: T35
**Reuses**: T34
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 3 targets; every test keeps its name; `tests/support/devices.rs` is gone
- [x] Plan lowered to 3; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(analog-solver): three targets on the device fixtures`

---

### T37: `piperine-digital-solver` tests: 16 targets become 3

**What**: Merge into `engine`, `plan`, `boundary` on the fixtures crate; `repoints/T37.tsv`.
**Where**: `crates/piperine-digital-solver/tests`
**Depends on**: T36
**Reuses**: T34
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 3 targets; every test keeps its name; `tests/support/devices.rs` is gone
- [x] Plan lowered to 3; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(digital-solver): three targets on the device fixtures`

---

### T38: `piperine-solver` tests I: protocol, devices, analyses

**What**: Merge the `protocol_*` targets into `protocol`, the `abi_*` into `abi_devices`, and the small-signal and periodic ones (ac, noise, pz, pss, sens, adjoint, tf) into `analyses`, on the fixtures crate; the 27 copies of `its_devices_pass_the_partials_verifier` leave with `replace` rows to the one of T34; `repoints/T38.tsv`.
**Where**: `crates/piperine-solver/tests`
**Depends on**: T37
**Reuses**: T34
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The three targets pass with `--test-threads=1` and with the default
- [x] Every other test keeps its name; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(solver): protocol, device and analysis targets merged`

---

### T39: `piperine-solver` tests II: transient, host

**What**: Merge the transient targets (reentry, truncation, checkpoint, landing, jump, crossing, stepper) into `transient` and the host ones (`host_*`, `live_params`, `probe_selection`, session) into `host`; `parity_baseline` stays; `tests/helpers/` is gone; `repoints/T39.tsv`.
**Where**: `crates/piperine-solver/tests`
**Depends on**: T38
**Reuses**: T34
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 7 targets in the crate (`context_init` stays its own: its header requires a fresh process); both merged targets pass with `--test-threads=1` and with the default
- [x] Plan lowered to 7 (6 plus `context_init`); Gate check passes: Ledger
- Coordinator amendment (user AFK, pending review): the approved text said 6 targets; `context_init` needs a fresh process, so the target count is 7.

**Tests**: integration
**Gate**: ledger

**Commit**: `test(solver): transient and host targets merged`

---

### T40: The four back-end crates' tests are clean

**What**: Close the allowance rows of abi, analog-solver, digital-solver and solver for `no_free_helper_function_in_test_code`, `no_test_support_is_shared_by_path` and `no_allow_in_test_code`: a remaining helper becomes a method of a fixture type.
**Where**: `crates/piperine-repository-guards/allowances`
**Depends on**: T39
**Reuses**: T34
**Requirement**: CC-12 (AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The four crates have no row in the three allowances. Closed in fix round 1 of phase 5: the 36 `test_helper_functions` rows of `#[cfg(test)]` helpers in back-end `src/` (abi `raw.rs` 1, analog-solver 6, solver 29) are gone, each helper being a method of a `Cases` struct of its test module; solver's `analyses/test_devices.rs` now only places the fixtures crate's devices (coordinator decision, user AFK, pending review: lane T edited those `src/` helpers for this round, which breaks the circular wait with lane K)
- [x] Gate check passes: Quick for the four crates

**Tests**: integration
**Gate**: quick

**Commit**: `test: no free helper or path include in the solver crates`

---

### Phase 6 tasks: B6a Owners in `msl/`: lexer, printer, parser

### T41: `Lexer` and `NumberLiteral` own the lexer

**What**: The 27 free functions of `msl/lexer.rs` become methods of `Lexer` and `NumberLiteral` (`classify_number`, 96 lines, split by literal kind); the two `expect`s (`:310,619`) become total (F2, §1.9).
**Where**: `crates/piperine-lang/src/msl/lexer.rs`
**Depends on**: T22
**Reuses**: findings.md §1.2 F2
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The crate's row for the file leaves the free-function allowance; `long_functions.tsv` rows of the file have a verdict
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `lex` and `lex_bytes`, now `Lexer::lex` and `Lexer::lex_bytes`)
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(msl): the lexer's functions have an owner`

---

### T42: `Printer` owns the printer; `print.rs` splits

**What**: The 9 free functions of `msl/print.rs` become methods of `Printer`; the file (1 028 lines) splits into `print/{items,expressions,hardware}.rs` (F5).
**Where**: `crates/piperine-lang/src/msl/print.rs`
**Depends on**: T41
**Reuses**: findings.md §1.2 F5
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No free function in the printer; the formatter's output is byte-identical (the crate's `msl_*` tests, unedited but for the one exception: the calls of `print`, now `Printer::print`)
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(msl): the printer owns its helpers`

---

### T43: The parser's input, recovery and diagnostics have owners

**What**: The 57 free functions of `msl/parser/{entry,base}.rs` become methods of `TokenInput`, `Recovery`, `ParseDiagnostics` and the entry type `Parser`; the bookkeeping `unwrap`s (`entry.rs:388,557-560`) become total.
**Where**: `crates/piperine-lang/src/msl/parser`
**Depends on**: T42
**Reuses**: findings.md §1.2 F1; Q4
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The two files leave the free-function allowance; `piperine_lang`'s public parse entry points are unchanged
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `parse` and `parse_bytes`, now `SourceParser::parse` and `SourceParser::parse_bytes`)
- [x] the `lang::In` row of `worklists/single_implementor_traits.tsv` (`msl/parser/base.rs`, a trait alias) has a verdict: removed, or kept with its reason written on the trait (T32): kept, reason on the trait
- [x] Gate check passes: Quick

**Deferred**: the six fragment entry points stay free functions in `entry.rs` (6 rows of `free_functions.tsv`, kept, none added) because as methods of `SourceParser` the worklist guard lists them in `test_only_items.tsv` (a re-export line counted as their one product use) and that would add six rows. They are owned by the grammar tasks that follow: T44 `parse_expr` (closed by T44: `ExpressionGrammar::parse`), T45 `parse_type`/`parse_pat`/`parse_generics`, T46 `parse_module_item`/`parse_block` (done: `ModuleGrammar::parse`, `ExpressionGrammar::parse_block`). All six are gone; the first box is ticked. The entry type is `SourceParser`, not `Parser`: `chumsky::Parser` is the trait every grammar file names through `use super::*`, and a local `Parser` shadows it.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(parser): input, recovery and diagnostics have owners`

---

### T44: `ExpressionGrammar`

**What**: `msl/parser/expr.rs`: the 14 free functions become methods of `ExpressionGrammar`, a production being a method that returns its parser; `build` (430 lines) becomes one method per precedence level and form.
**Where**: `crates/piperine-lang/src/msl/parser/expr.rs`
**Depends on**: T43
**Reuses**: T43
**Requirement**: CC-04
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] The file leaves the free-function allowance; `build`'s row of `long_functions.tsv` is `split` (the rows of `build`, `block_like` and `stmt` are deleted: every method of `ExpressionGrammar` is under 60 lines, and the guard fails a row whose item is gone)
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `parse_expr`, now `ExpressionGrammar::parse`)
- [x] Gate check passes: Quick

**Closed from T43**: `parse_expr` is `ExpressionGrammar::parse` (its `free_functions` and `undeclared_words` rows deleted, none added). `parse` is a word product code spells on many lines, so the worklist guard does not list it in `test_only_items.tsv`.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(parser): the expression grammar is a type`

---

### T45: `TypeGrammar`, `PatternGrammar`, `ItemGrammar`

**What**: The 23 free functions of `msl/parser/{ty,pat,item}.rs` become methods of the three grammar types.
**Where**: `crates/piperine-lang/src/msl/parser`
**Depends on**: T44
**Reuses**: T44
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The three files leave the free-function allowance
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `parse_type`, `parse_pat` and `parse_generics`, now `TypeGrammar::parse`, `PatternGrammar::parse` and `GenericsGrammar::parse`)
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(parser): type, pattern and item grammars are types`

---

### T46: `ModuleGrammar` and `ParseCheck`

**What**: The 13 free functions of `msl/parser/msl.rs` become methods of `ModuleGrammar` and the 16 of `check.rs` methods of `ParseCheck`; `msl/diag.rs`'s free functions get their owner.
**Where**: `crates/piperine-lang/src/msl/parser`
**Depends on**: T45
**Reuses**: T44
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `crates/piperine-lang/src/msl` has no row in the free-function allowance
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `parse_module_item`, `parse_block` and `render`, now `ModuleGrammar::parse`, `ExpressionGrammar::parse_block` and `Diagnostic::render`)
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(parser): the module grammar and the parse check are types`

---

### Phase 7 tasks: B6a Owners in `pom/`, and the front end's small defects

### T47: `Classifier` owns classification

**What**: The 32 free functions of `pom/resolve/classify.rs` become methods of `Classifier`, which holds the `Ctx` they thread (F3).
**Where**: `crates/piperine-lang/src/pom/resolve/classify.rs`
**Depends on**: T46
**Reuses**: findings.md §1.2 F3
**Requirement**: CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The file leaves the free-function allowance
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(pom): the classification pass is a type`

---

### T48: Each resolution pass is a type

**What**: The passes whose entry is a free `run` (`pom/resolve/{mod,members,shape,leaves}.rs`) and the free functions of `scopes.rs` and `imports.rs` become `NameResolution`, `MemberResolution`, `ShapeCheck`, `LeafResolution` and methods of the scope and import types; `resolve/mod.rs` (167 lines) keeps declarations only and its hygiene exemption is deleted (M4).
**Where**: `crates/piperine-lang/src/pom/resolve`
**Depends on**: T47
**Reuses**: findings.md §1.2 F4
**Requirement**: CC-04, CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `pom/resolve` has no row in the free-function allowance and no hygiene exemption
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the hygiene registry entry of `resolve/mod.rs` in the guards' `suite_hygiene.rs`, removed with the exemption)
- [x] `DeferReason::InferredGenerics` (`lang/src/pom/resolution.rs`), never referenced (T30, findings 4.1), is removed
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(pom): each resolution pass is a type`

---

### T49: `BodyWalk`, and the rest of `pom/` has owners

**What**: `pom/body.rs:269-345` and `reflect/body.rs:621-660` become `BodyWalk`; the free functions of `pom/{index,to_ast,source,crates,design}.rs` and `pom/lower/mod.rs` get the owner of the data they read; `lower/mod.rs` (160 lines) keeps declarations only; the two `SPEC_DEVIATION` comments of `pom/{body,source}.rs` are closed as T31 does.
**Where**: `crates/piperine-lang/src/pom`
**Depends on**: T48
**Reuses**: findings.md §1.2 F4
**Requirement**: CC-04, CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `pom/` outside `builtin.rs` and `reflect/` has no row in the free-function allowance; no `SPEC_DEVIATION` in the crate
- [x] `cargo test -p piperine-lang` passes with no existing test edited (the one exception: the calls of `is_crate_name`, now `CrateGraph::is_crate_name`, in `lang/tests/pom_crates.rs`, `piperine-cli` and `piperine-project`; and the hygiene registry entry of `lower/mod.rs`)
- [x] `Ty::has_repr` (`lang/src/types/ty.rs`), never referenced (T30, findings 4.1), is removed
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(pom): walkers and lookups have owners`

---

### T50: Reflection: one file per handle family

**What**: `pom/reflect/mod.rs` (512 lines) keeps declarations only; `reflect/hardware.rs` (1 110 lines, 14 handles) splits into `module.rs`, `instance.rs`, `behavior.rs`, `nature.rs`; the free functions of `reflect/{mod,items,hardware,body}.rs` get owners; the last hygiene exemption is deleted. `docs/pom/` paths follow.
**Where**: `crates/piperine-lang/src/pom/reflect`
**Depends on**: T49
**Reuses**: findings.md §5, M4
**Requirement**: CC-02, CC-04
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No registered oversized `mod.rs`; every public path of `piperine_lang::pom` is unchanged
- [x] Verdicts in `test_only_items.tsv` for the POM's reflection items (kept: the public reflection surface `docs/pom/` documents)
- [x] `GenericParam::default_type` (`lang/src/pom/reflect/items.rs`), never referenced (T30, findings 4.1), is removed
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(pom): reflection handles one family per file`

---

### T51: `DynamicInteger` lives in `piperine-numbers`

**What**: Move `lang/src/elab/consts/integers.rs` (`DynamicInteger`, 50 methods) to `piperine-numbers`, documented under its `#![deny(missing_docs)]` (A6); the constant evaluator imports it.
**Where**: `crates/piperine-numbers/src`
**Depends on**: T50
**Reuses**: findings.md §1.6 A6
**Requirement**: CC-03
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The A6 row leaves the `boundaries` allowance; `crates/piperine-numbers/tests/purity.rs` passes
- [x] `BinaryFormat::round_integer` (`numbers/src/format.rs`), never referenced (T30, findings 4.1), is removed
- [x] the `numbers::Limbs` row of `worklists/single_implementor_traits.tsv` has a verdict: the trait is removed, or kept with its reason written on it (T32)
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(numbers): the dynamic integer belongs to the numbers crate`

---

### T52: One `LogicPattern`, one reading of an out-of-range float

**What**: `LogicPattern` is declared once (`piperine-lang`) and `api/src/logic_pattern.rs` is gone; the text of an out-of-range float is read by one type that `lang/src/elab/override_text.rs` and `api/src/param_text.rs` both use (A4).
**Where**: `crates/piperine-lang/src/types/logic_pattern.rs`
**Depends on**: T51
**Reuses**: findings.md §1.6 A4
**Requirement**: CC-03
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `no_type_of_the_inventory_is_defined_in_two_crates` passes with no allowance row
- [x] Gate check passes: Quick, and `cargo test -p piperine-api`

**Tests**: integration
**Gate**: quick

**Commit**: `refactor(lang): one logic pattern and one float-text reader`

---

### Phase 8 tasks: B5a Owners in ir, plan, transpile, interp, project, api

### T53: `ir::Checker` becomes three checks

**What**: `ir/src/check.rs` (2 411 lines): `IdCheck` (dangling ids), `TypeCheck` (one method per `Expr` variant in place of the 518-line `expr`), `ClassCheck`, under `check/{ids,types,classes,statements}.rs` (G4).
**Where**: `crates/piperine-ir/src/check`
**Depends on**: T32
**Reuses**: findings.md §1.4 G4
**Requirement**: CC-05 (AC 2), CC-06
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] `Ir::check` reports the same errors in the same order (the crate's tests, unedited); the file's rows of `long_functions.tsv` have a verdict
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(ir): the check is three passes`

---

### T54: `ir::Printer` per section

**What**: `ir/src/print.rs` (1 626 lines) splits into `print/{body,expression,arenas}.rs`; `body` (241 lines) and `arenas` (130) become one method per section; the exhaustive `expr` table is `kept: one arm per variant` (G6).
**Where**: `crates/piperine-ir/src/print`
**Depends on**: T53
**Reuses**: findings.md §1.4 G6
**Requirement**: CC-06
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The printed IR is byte-identical (the crate's text tests, unedited)
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(ir): the printer has one file per section`

---

### T55: The IR model: one file per family

**What**: `ir/src/model.rs` (1 388 lines, 76 types) splits into `model/{body,analog,digital,value,function,types}.rs` along the comment banners the file already has; `model.rs` re-exports every path.
**Where**: `crates/piperine-ir/src/model`
**Depends on**: T54
**Reuses**: findings.md §5
**Requirement**: CC-02
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] Every `piperine_ir::model::…` path compiles unchanged across the workspace
- [x] `crates/piperine-ir/src/build.rs` holds no `panic!` on an out-of-range net, instance or slot: the 6 sites of `resolve_net`, `bind_nets`, `bind_reached_node` and `bind_reached_net` return the typed `BuildError`; the five call sites in `piperine-lang/src/elab/{place,resolvers}.rs` are **call-site changes only** (each reports `Elaboration::internal_error` with the error's text), and the test calls take `.unwrap()`
- [ ] (owned by T96, coordinator decision, user AFK, pending review: `DigitalLowering` moves most of the callers) the 7th site, `body_data` (`IrBuilder::body_data`, behind 22 builder methods such as `carrier`, `drive`, `event`): returning an error changes those 22 signatures and about 30 call sites in `piperine-lang/src/elab/{carriers,resolvers,body,children}.rs`, which is lane F's code, more than call-site edits; reported to the coordinator
- [x] The error path has a test: `build::tests::a_builder_call_with_an_id_it_never_handed_out_names_the_id_and_the_count` drives each of the four `BuildError` variants and reads its message (fix round 1, P8-5)
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(ir): the object model one family per file`

---

### T56: IR dependencies: the results apart from the walk

**What**: `ir/src/deps.rs` (1 320 lines): `Deps`, `BodyDeps`, `Sources` in their own files; `Walk::expr` (212 lines), `body` (144) and `finish` (110) split by form.
**Where**: `crates/piperine-ir/src/deps`
**Depends on**: T55
**Reuses**: findings.md §5
**Requirement**: CC-06
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate's dependency tests pass unedited; the file's rows of `long_functions.tsv` have a verdict
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(ir): dependency results apart from their walk`

---

### T57: `BodyPlanBuilder`; `plan/digital` by table

**What**: `BodyPlan::new` (292 lines) becomes `BodyPlanBuilder` with one method per table (terms, pins, sources, functions) (G10); `plan/src/digital.rs` (950 lines) splits into `digital/{carriers,records,reactions}.rs`.
**Where**: `crates/piperine-plan/src`
**Depends on**: T56
**Reuses**: findings.md §1.4 G10
**Requirement**: CC-06
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate's tests pass unedited; `BodyPlan::new`'s row is `split`
- [x] Gate check passes: Golden

- [x] `Digital::functions` verdict `split` (fix round 1, P8-2): one method per function family (`cross_functions`, `tolerance_functions`, `drive_functions`, `event_functions`, `delayed_functions`, `rearm_functions`) and `declare_function`; the row is gone because every part is under 60 lines

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(plan): a builder with one method per table`

---

### T58: `ValuePrinter` becomes three printers

**What**: `transpile/src/print/value.rs` (1 641 lines, 116 methods, 22 fields): `ExpressionPrinter`, `StatementPrinter`, `RecordPrinter`, each holding the fields it reads (G5); the unit tests of the file move with their printer.
**Where**: `crates/piperine-transpile/src/print`
**Depends on**: T57
**Reuses**: findings.md §1.4 G5
**Requirement**: CC-05 (AC 2)
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] The transpile goldens are byte-identical
- [x] Gate check passes: Golden
- [x] Test calls edited because a `pub` fn changed owner: `ValuePrinter::function` is `ExpressionPrinter::function` in `crates/piperine-transpile/tests/{aggregates,control,generics,number_widths}.rs` (the import and each call); the file's own unit tests moved with it to `print/expression.rs` (`use super::ExpressionPrinter`), and the two proofs of `ir-rust` that name them (C4, C67) and their rows in `uncited_tests.tsv` follow the module path

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(transpile): expression, statement and record printers`

---

### T59: The interpreter: `walk/` by statement family

**What**: `interp/src/walk.rs` (896 lines) splits by statement family; the crate doc says what the crate is (Q10: the reference for the analog core; it refuses every later form by name and gains no refusal test).
**Where**: `crates/piperine-interp/src/walk`
**Depends on**: T58
**Reuses**: findings.md §5; Q10
**Requirement**: CC-02
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate's tests pass unedited
- [x] `Walk::form_name` verdict `kept: one arm per variant, every arm a one-line name` (fix round 1, P8-2): all 60 arms are `Expr::X { .. } => "X"`
- [x] Gate check passes: Quick, and `cargo test -p piperine-cli --test twins`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(interp): the walk one file per statement family`

---

### T60: `piperine-project`: five owners

**What**: The 20 free functions of `project/src/*.rs` become methods of `Resolver`, `Lockfile`, `Version`, `GitCheckout` and `Project` (F12).
**Where**: `crates/piperine-project/src`
**Depends on**: T59
**Reuses**: findings.md §1.2 F12
**Requirement**: CC-04
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the free-function allowance; the cli's and api's calls follow in the same commit
- [x] `Walk::dependency` and `Walk::package` verdict `split` (fix round 1, P8-2): `dependency_source`, `apply_references` and `authors` are methods; both rows are gone
- [x] The fifth owner is `ProjectRoot`, not the design's `Project` (coordinator decision, pending review): `piperine-api` declares `Project` (`api/src/project.rs`) and `repeated_type_names` refuses a second type of that name; `ProjectRoot` holds the two F12 functions `find_root` and `load` (fix round 1, P8-4)
- [x] Gate check passes: Quick, and `cargo test -p piperine-cli`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(project): resolver, lockfile, version, checkout and project`

---

### T61: `Session`: one runner per analysis family

**What**: `api/src/session.rs` (1 087 lines): `Session::analysis` (179 lines) dispatches to one runner type per analysis family; opening (plan, transpile-or-interpret, bind) reads in the order of the data path (G8, M9).
**Where**: `crates/piperine-api/src/session`
**Depends on**: T60
**Reuses**: findings.md §1.4 G8
**Requirement**: CC-05 (AC 2), CC-08
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `Session`'s public methods are unchanged; the crate's tests pass unedited
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(api): one runner per analysis family behind the session`

---

### T62: The run request: one reader per key group

**What**: `api/src/request.rs` (1 271 lines) splits into `request/{run_table,overrides,options,grid}.rs`; `Keys::spec` (185 lines, 38 fields) becomes one reader per key group; the 6 free functions become methods of `Keys` (G9, F13).
**Where**: `crates/piperine-api/src/request`
**Depends on**: T61
**Reuses**: findings.md §1.4 G9
**Requirement**: CC-04, CC-06
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the free-function allowance; the request tests pass unedited
- [x] `Source::key` verdict `split` (fix round 1, P8-2): the table arms are `numbers` and `simparam_table`, the refusal of an unknown key is `unknown_key`; the function is 59 lines and its row is gone
- [x] Gate check passes: Quick, and `cargo test -p piperine-cli`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(api): the run request reads one key group at a time`

---

### Phase 9 tasks: B2b IR fixtures, one compile cache, more merges

### T63: The IR fixtures crate

**What**: Create the dev-only crate `piperine-ir-fixtures` from `ir/tests/support/{digital,devices}.rs` and `transpile/tests/support/mixed.rs`: the hand-built bodies as types (`Buck::dpwm`, 173 lines, one method per block).
**Where**: `crates/piperine-ir-fixtures/src/lib.rs`
**Depends on**: T40, T62
**Reuses**: T34's pattern
**Requirement**: CC-12 (AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The crate builds with `#![deny(missing_docs)]` and no free function; its bodies pass `Ir::check`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test: hand-built ir bodies as one fixtures crate`

---

### T64: ir, plan and interp tests merged

**What**: `piperine-ir` 15 → `model`, `text`; `piperine-plan` 9 → `shape`, `circuit`; `piperine-interp` 7 → `interpreter`, on the IR fixtures; the `#[cfg(test)] #[path]` include and its `#[allow(dead_code)]` in `interp/src/lib.rs` go; `repoints/T64.tsv`.
**Where**: `crates/piperine-ir/tests`
**Depends on**: T63
**Reuses**: T63
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 5 targets across the three crates; every test keeps its name
- [x] Plans lowered; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(ir): ir, plan and interpreter targets merged`

---

### T65: `piperine-transpile` tests: 29 targets become 5

**What**: Merge into `print`, `compile` (cache, rustc, load, compiled), `digital`, `analog`, `golden`, on the IR fixtures; the three `#[cfg(test)] #[path]` includes of `transpile/src/lib.rs` go; `repoints/T65.tsv`.
**Where**: `crates/piperine-transpile/tests`
**Depends on**: T64
**Reuses**: T63
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 5 targets; every test keeps its name; the goldens are untouched
- [x] Plan lowered to 5; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(transpile): five targets on the ir fixtures`

---

### T66: One compile cache per test run

**What**: `piperine-parity` gains `CompileCache::shared()`: one directory under the target directory for the whole run; the 32 `static CACHE: OnceLock<TempDir>` of api, cli, parity and the root use it. The task first proves the transpiler's cache is safe under two writers (a test with two processes) and adds the lock if it is not.
**Where**: `crates/piperine-parity/src/compile_cache.rs`
**Depends on**: T65
**Reuses**: findings.md §3.2
**Requirement**: CC-12 (AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] `grep -r 'static CACHE' crates tests` finds nothing; a run leaves no directory in `TMPDIR`
- [x] `two_processes_share_one_cache` passes in `piperine-parity`'s `harness` tests
- [x] Gate check passes: Quick for parity, api, cli and the root's `integrated`

**Tests**: integration
**Gate**: quick

**Commit**: `test(parity): one compile cache for a test run`

---

### T67: `piperine-api` tests: 27 targets become 5

**What**: Merge into `session`, `host`, `records`, `params`, `analyses`; shared helpers (`Bench::settings`, `Kept::record`, `Ignore::record`) are methods of one fixture type in `tests/support/`; `repoints/T67.tsv`.
**Where**: `crates/piperine-api/tests`
**Depends on**: T66
**Reuses**: findings.md §3.5
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 5 targets (the buck one stays `test = false`); every test keeps its name
  - Departure: 6 targets, `session`, `host`, `records`, `params`, `analyses` and `memory`. `memory` needs its own process because its counting `#[global_allocator]` measures the whole process: the two tests that measure take its turn (`Counting::alone`) and nothing else runs beside them. The shared sinks and settings are `piperine_parity::sinks::{Ignore, Kept}` and `CompileCache::settings`, not a support module of the crate. T67's commit subject says "five targets" for a commit that makes six.
- [x] Plan lowered; Gate check passes: Ledger
  - Departure: api went 26 to 6, not 5.

**Tests**: integration
**Gate**: ledger

**Commit**: `test(api): five targets and one fixture type`

---

### T68: cli, numbers and project tests merged

**What**: `piperine-cli` 10 → `commands`, `book`, `twins` (the two buck targets stay); `piperine-numbers` 8 → `integers`, `floats` with their optimised profile; `piperine-project` 5 → `project`; `repoints/T68.tsv`.
**Where**: `crates/piperine-cli/tests`
**Depends on**: T67
**Reuses**: findings.md §3.8
**Requirement**: CC-12 (AC 3)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 6 default targets across the three crates; every test keeps its name; `binary` and `shared_cache` exist once
  - Departure: they exist no more. A call is `PathBuf::from(env!("CARGO_BIN_EXE_piperine"))` or `CompileCache::shared().path()` (T66's one cache), so no copy of either is left. The cli has 3 targets (`commands`, `book`, `twins`), numbers 2, project 1.
- [x] Plans lowered; Gate check passes: Ledger

**Tests**: integration
**Gate**: ledger

**Commit**: `test(cli): cli, numbers and project targets merged`

---

### Phase 10 tasks: B6b `Checker` split, `types/` regrouped

### T69: `CheckState`: the checker's fields by concern

**What**: Partition the 68 fields of `Checker` into `ValueTables`, `PatternTables`, `ModuleTables`, `AnalogTables`, `CarrierTables`, `GenericsTables`, the existing `TraitTable` and the result `Types`, held by `CheckState`; `Checker` holds the state and the worklist. No method moves; every access goes through the table.
**Where**: `crates/piperine-lang/src/types/check.rs`
**Depends on**: T52
**Reuses**: design.md "Splitting `Checker`"
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] `Checker` has two fields; each table struct documents what it holds
- [x] `cargo test -p piperine-lang` passes with no existing test edited
- [x] Gate check passes: Golden
  - Note (P10-3): T69's What names a `PatternTables`; none exists. No field of the checker belongs to patterns alone (a pattern reads the value tables and the type tables), so `types/pattern/` has no table struct of its own (commit c0a1b5786).

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): the checker's state one table per concern`

---

### T70: `ExpressionTyping` and `types/value/`

**What**: Move the files design.md lists into `types/value/` and their methods from `impl Checker` to `impl ExpressionTyping`; `ValueTables`' fields become private to the directory.
**Decision (coordinator, user AFK, pending review)**: every typing view (`ExpressionTyping`, `PatternTyping`, `ModuleTyping`, `AnalogTyping`, `CarrierTyping`, `GenericsSolver`) borrows `&mut Checker`, not `&mut CheckState` as design.md's sketch says: `reach` and `check_ahead` use the worklist and re-enter `declaration()`, so a view must reach the worklist. The worklist stays in `Checker`, so "`Checker` has two fields" (T69, T76) stays true. A view is declared in its directory's `mod.rs` (the guard `an_inherent_impl_lives_with_its_type` accepts impls below the declaring `mod.rs`), derefs to `Checker` for what is no concern of its own (reporting, the worklist), and a call into another concern's method goes through `Checker`'s accessor (`self.expressions().check(..)`). A table's fields are private to its directory; another concern asks through a method of the table.
**Where**: `crates/piperine-lang/src/types/value`
**Depends on**: T69
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in `types/value/`; the diagnostics of every test are unchanged in text and order
  - Note: no test edited, and no call path of a moved `pub` item either: every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): expression typing owns its methods`

---

### T71: `PatternTyping` and `types/pattern/`

**What**: The same for `patterns.rs`, `aggregate_patterns.rs`, `cover.rs`, `logic_pattern.rs`.
**Where**: `crates/piperine-lang/src/types/pattern`
**Depends on**: T70
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in `types/pattern/`
  - Note: no test edited; every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): pattern typing owns its methods`

---

### T72: `GenericsSolver`, `TraitTable` and their directories

**What**: The same for `types/generics/` (generics, generic values, inference, substitution, obligations, bounds, module bounds, module generics) under `GenericsSolver`, and for `types/traits/` (traits, coherence, derives, repr) as methods of `TraitTable`.
**Decision (coordinator, user AFK, pending review)**: the methods of `types/traits/` report diagnostics and reach declarations, which a table of impls cannot do, so they are methods of a view, `TraitTyping`, declared in `traits/mod.rs` over the unchanged data type `ImplTable` (`CheckState::traits`); `traits.rs`, which declares `ImplTable`, becomes `traits/impl_table.rs`.
**Where**: `crates/piperine-lang/src/types/generics`
**Depends on**: T71
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in the two directories
  - Note: no test edited; every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): the generics solver and the trait table own their methods`

---

### T73: `ModuleTyping` and `types/module/`

**What**: The same for module, result, generation, templates, template items, param requirement, reach, bundle, bundle handles, handles and record.
**Where**: `crates/piperine-lang/src/types/module`
**Depends on**: T72
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in `types/module/`
  - Note: no test edited; every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): module typing owns its methods`

---

### T74: `AnalogTyping` and `types/analog/`

**What**: The same for analog, continuity, nature and nature rules.
**Where**: `crates/piperine-lang/src/types/analog`
**Depends on**: T73
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in `types/analog/`
  - Note: no test edited; every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): analog typing owns its methods`

---

### T75: `CarrierTyping` and `types/carrier/`

**What**: The same for carrier, definition, coverage, element target, event and reaction.
**Where**: `crates/piperine-lang/src/types/carrier`
**Depends on**: T74
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-02
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Checker` in `types/carrier/`
  - Note: no test edited; every moved item was `pub(super)`.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(types): carrier typing owns its methods`

---

### T76: `Checker` keeps the worklist

**What**: `types/table.rs` splits into `result_table.rs` (`Types`) and `callee.rs`; `model.rs` becomes `whole_model.rs`; `check.rs` holds the declaration worklist and the pass order; the allowance row of `Checker` in `an_inherent_impl_lives_with_its_type` is deleted; `types/`'s rows of `long_functions.tsv` have verdicts.
**Note (fix round 1, from verification P10-2)**: the first pass left `check.rs` carrying reporting, type lowering, signatures and the declaration passes. Round 1 moved them to their owners: reporting to the methods of `Diagnostics` (`Checker` keeps one-line forwarders of `report`, `coded`, `refuse`, `refuse_with`, and the three `mismatch*`, which need the design or `ModuleTyping`, plus `file_of_expr`: about 200 call sites ask `Checker` for them); type lowering, `function*`, `constant` and the signatures to `ExpressionTyping` (`value/lowering.rs`, `value/functions.rs`); `module`, `module_of`, `module_item`, `inside_generation` to `ModuleTyping` (`module/body.rs`). `check.rs` holds the worklist, the pass order, the accessors and those forwarders.
**Where**: `crates/piperine-lang/src/types/check.rs`
**Depends on**: T75
**Reuses**: T69
**Requirement**: CC-05 (AC 2), CC-06
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `an_inherent_impl_lives_with_its_type` passes under `**Run ownership**` with no row for `Checker`
  - Note: the last row, `attributes.rs`, went when `AttributeCatalogue::misplaced` took over `check_attributes`.
- [x] `types/` holds 8 files at its root and 6 directories, as design.md's map
  - Note: the count in this box was a slip. design.md's map lists seven directories under `types/` (`value`, `pattern`, `module`, `analog`, `carrier`, `generics`, `traits`), and the root files are `attributes`, `callee`, `catalogue`, `check`, `mod`, `result_table`, `ty`, `whole_model`. The tree has seven.
- [x] Gate check passes: Golden
  - Note: also run, beyond the gate: `cargo test -p piperine-cli --test twins` and `cargo test -p piperine-parity`.

**Tests**: integration
**Gate**: golden

**Commit**: `refactor(types): the checker is its worklist`

---

### Phase 11 tasks: B5b Owners in abi, analog-solver, digital-solver, solver

### T77: `Validator` and `Thunk` own the ABI's functions

**What**: The 32 free functions of `abi/src/{validate,thunk,raw,verify,caller,layout,device,shape}.rs` become methods: `Validator` (holding the `Rule` list it reports; `cell_bytes`, 97 lines, split), `Thunk<D>`, and the type each remaining one reads; the 11 `extern "C"` functions stay (the exceptions of CC-04) and the allowance lists them by name (F11).
**Where**: `crates/piperine-abi/src`
**Depends on**: T40, T62
**Reuses**: findings.md §1.2 F11
**Requirement**: CC-04
**Lane**: K
**Executor**: Opus

**Done when**:

- [ ] The crate's free-function allowance holds exactly the 10 `extern "C"` functions of findings.md §1.2; `unsafe` is still only in `raw`, `thunk`, `caller`
  - Not met as written. 30 of the 32 rows are closed (`Validator`, `Thunk<T>`, `Verdict::of_partials`, `Shape::cell_lens`, `Layout::equals`, `Field::leaf_size`, `Pod::{from_bytes, from_bytes_mut, as_bytes}`, `Note::EMPTY`, `ShapeBuf::index`, `Handle::check_cells`). Two rows stay, `thunk.rs::module` and `thunk.rs::library`: generated code spells `use piperine_abi::thunk::{library, module};` and `module::<T>(..)`, so moving them changes the five transpile goldens by more than identifiers, which no row of design.md "What may move" allows (CC-09). The 10 `extern "C"` functions are not allowance rows: the guard permits them itself (`FreeFunctionPermit::ForeignAbi`), and a row for them would be stale. `unsafe` is still only in `raw`, `thunk`, `caller` (true).
  - Phase 11 fix round 1 (P11-4): the two rows are recorded as CC-04 exceptions in findings.md §1.2 (named, with the reason; owner: user review at T155 / device-abi-simplification). The goldens are not changed here; this box stays unticked until that review closes them.
  - Departure (P11-9): `Validator` holds the `Shape` it validates and returns the first `Rule` it finds broken, not the `Rule` list. The list is only the order of the checks, so a value that holds nothing but that order would own no state; the shape is what every check reads, which makes it the owner of the checks.
- [x] The fixtures crate and the transpiler's printed calls follow in the same commit; goldens byte-identical
  - Call-path edits of moved `pub` items (the one exception to "a refactor edits no test"): `validate(..)` → `Validator::validate(..)`, `layout_eq(..)` → `Layout::equals(..)`, `leaf_size(..)` → `Field::leaf_size(..)`, `cell_lens(shape, ..)` → `shape.cell_lens(..)`, `verify_partials(..)` → `Verdict::of_partials(..)`, `module_with(..)` → `Thunk::module_with(..)`, and their imports, in the tests of abi, analog-solver, digital-solver, solver, plan, transpile, interp, parity and root `tests/integrated/package.rs`, and in `device-fixtures/src/partials.rs`
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(abi): a validator and a thunk type own the free functions`

---

### T78: `abi/raw` by section of the contract

**What**: `abi/src/raw.rs` (1 138 lines, 27 `#[repr(C)]` types, 97 constants) splits into `raw/{views,shape,calls,constants}.rs` following abi.md's sections; `raw.rs` re-exports every path.
**Where**: `crates/piperine-abi/src/raw`
**Depends on**: T77
**Reuses**: findings.md §5
**Requirement**: CC-02
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] Every `piperine_abi::raw::…` path compiles unchanged; the layout tests pass unedited
  - Departure (P11-8): three tests changed, by file path and not by call path, because the split moves the text they read: `abi/tests/contract/contract.rs` (`ContractReading::raw_sources`, and the `raw` directory skipped by the no-`unsafe` scan), `transpile/tests/abi_source.rs` (a recursive `SourceTree` over `raw/`), `transpile/tests/cache.rs` (`raw.rs` → `raw/shape.rs`, including one assertion message). None is weaker: the pointer-field scan still reads all raw text, the `unsafe` scan still covers every non-raw file (`seen >= 6` holds), and the cache test still finds and replaces the `Field` struct.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(abi): the raw layout one file per contract section`

---

### T79: The analog capabilities own their stamping

**What**: The 28 free functions of `analog-solver/src/device/*.rs` become methods of `DdtStamp`, `FlowStamp`, `DelayStamp`, `LimitState`, `Watches` and `SmallSignal`, each holding the part of `Assembly` it reads; `stamp_validation.rs`, `crossing.rs` and `math/integration.rs` get their owners (F8).
**Where**: `crates/piperine-analog-solver/src/device`
**Depends on**: T78
**Reuses**: findings.md §1.2 F8
**Requirement**: CC-04
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the free-function allowance
- [x] Gate check passes: Quick, and `cargo test -p piperine-solver`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(analog-solver): each capability owns its stamps`

---

### T80: `AnalogPlan::bind_instance` by step

**What**: `bind_instance` (260 lines, `device/plan.rs:283`) becomes a method of `AnalogPlan` split by what it binds (terminals, branches, capability parts).
**Where**: `crates/piperine-analog-solver/src/device/plan.rs`
**Depends on**: T79
**Reuses**: findings.md §1.5
**Requirement**: CC-06
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] Its row of `long_functions.tsv` is `split`; the crate's rows all have verdicts
  - Departure: the row is deleted, not marked `split`: `bind_instance` is no longer long, and the guard refuses a row whose item is not. `Assembly::param_stamps` was split too and its row deleted. Phase 11 fix round 1 (P11-2): `NewtonRaphsonSolver::solve` and `solve_with_strategy` are split by verbatim extraction (`iterate`, `iterate_timed`, `seed_guess`, `exhausted_after`) and their rows are deleted; the crate has no row left.
- [x] Gate check passes: Quick, and `cargo test -p piperine-solver`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(analog-solver): binding an instance one step per method`

---

### T81: `ReactionRun` owns the digital execution

**What**: The 15 free functions of `digital-solver/src/run.rs` become methods of `ReactionRun`, which holds the engine parts the 8-to-10-parameter lists pass around; `#[allow(clippy::too_many_arguments)]` (`:764`) is deleted; `call_reaction` (148 lines) and `run_reactions` (123) split (F6).
**Where**: `crates/piperine-digital-solver/src/run.rs`
**Depends on**: T80
**Reuses**: findings.md §1.2 F6
**Requirement**: CC-04, CC-06
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] No free function and no `#[allow]` in the file; no function of it takes more than 5 parameters beyond `self`
  - Departure: two owners, not one. The D half (`write_net`, `write_element`, `fire_net`, `run_functions`, `run_cone`, `walk`, `call_function`, `apply`, `relax`) borrows the plan shared and the store mutably, the R half (`run_reactions`, `call_reaction`) the plan mutably and the store shared, and `Digital::shadow` has only `&self.plan`: one type holding both borrows cannot be built there. So `FunctionRun` (plan, store, dirty set, observer) owns D and `ReactionRun` (plan, snapshot, samples, ambient, instant, queue, observer, commit counter, settle commits) owns R. `fired_reactions` became `Firing::fired`, `cell_bytes` `CellReader::bytes` (with the `WHOLE`-read input loop the two calls duplicated, `CellReader::inputs`), `earliest_other` `LatestCalls::earliest_other`, `fault` `DigitalError::device_fault` (in `error.rs`). `call_reaction`'s commit closure became `CommitCheck` (`accept` → `plan_commit` → `statement` / `due` / `target`); `run_reactions` splits into `Job::list`, `call_all`, `cut_horizon`, `queue_commits`, `queue_commit`; `relax` into `RelaxGroup`, `relax_passes`, `hold_pass`.
  - Fix round 1 (P11-3, P11-6): `Digital::microsteps` is split (`resume_microstep`, `scan_nets`, `not_quiet`, `begin_microstep`, `live_at`, `suspended_for_host`, `analog_values`, `report`, `landing_after_functions`, with the private `Reached`) and its long-function row deleted; the fields of `ReactionRun`, `FunctionRun`, `CommitCheck` and `CellReader` carry `///`.
- [x] Gate check passes: Quick, and `cargo test -p piperine-solver`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(digital-solver): a reaction run owns the execution`

---

### T82: `DigitalPlan` and `Reachability`

**What**: The 12 free functions of `digital-solver/src/{plan,dag}.rs` become methods of `DigitalPlan` and `Reachability` (`analyze`, 102 lines, split) (F7).
**Where**: `crates/piperine-digital-solver/src/plan.rs`
**Depends on**: T81
**Reuses**: findings.md §1.2 F7
**Requirement**: CC-04
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the free-function allowance
  - Fix round 1 (P11-3): `Dag::build` is split (`refuse_cycles_outside_relax`, `group_steps`, `order_groups`) and its long-function row deleted.
- [x] Gate check passes: Quick, and `cargo test -p piperine-solver`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(digital-solver): the plan and its reachability are types`

---

### T83: `Bind::run` by pin role

**What**: `solver/src/core/bind.rs`: `bind` (371 lines) becomes `Bind::run` with one method per pin role (PORT, PARAM, GLOBAL, PRIVATE, the four the module doc names); the file's other 4 free functions get owners (F9).
**Where**: `crates/piperine-solver/src/core/bind.rs`
**Depends on**: T82
**Reuses**: findings.md §1.2 F9
**Requirement**: CC-04, CC-06
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] S21 (user, 2026-11-27): the ground is spelled `gnd` only. `GroundName` accepts `gnd`; the ground net's label (`core/net.rs`) prints `gnd`; `GND`, `vss` and `VSS` given as a node name are refused with an error naming `gnd`, in the builder and in a noise request (`api/src/noise.rs`); `edge_gnd_name_routes_to_ground` becomes a test of the refusal (a `replace` row)
  - `GroundName::refusal` words the one error. `CircuitBuilder::node` keeps returning a reference (its signature is unchanged) and records the refusal; `build` fails with it, so no circuit is ever built on such a node. The replace row is `repoints/T83.tsv` (`edge_a_ground_alias_is_refused`). `net.rs`'s `ground_is_a_pseudo_net_with_no_index` now asserts the label `gnd` (the S21 consequence). No example, Book listing, golden, fixture or spec page used `GND`, `vss` or `VSS` as ground; nothing printed moved.
  - Behaviour change, plainly (S21): the ground net's label is `gnd` where it was `GND` (`Net::ground().label()`, and `NodeIdentifier::Gnd` displays `gnd` too, fix round 1), and `GND`, `vss`, `VSS` no longer route to ground: the builder records a refusal that `build` raises. Fix round 1 (P11-1): a name is refused only when nothing in the design resolves under it. The builder only ever sees resolved full paths (`Top.vss`, never a bare `vss`), so a design's own `vss` never reaches the refusal; the noise request resolves the name first and refuses `GND`/`vss`/`VSS` (naming `gnd`) only when it resolves to nothing. Tests: `piperine-api/tests/noise.rs`, module `ground_spellings`: `a_node_named_like_a_ground_alias_is_an_output` (a design node `vss` is an output of a noise run) and `a_ground_alias_naming_nothing_is_e0801_naming_gnd` (`GND` naming nothing is `E0801` naming `gnd`).
- [x] No free function in the file; `bind`'s row is `split`
  - Departure: the row is deleted, not marked `split`: no method of the split is over the limit, and the guard refuses a row whose item is no longer long. `bind` is `Bind::run`; the pins bind through `continuous_pin` (PORT/PRIVATE, with `hold_and_tolerance`), `discrete_pin` → `discrete_port`, `parameter_pin`, `global_pin` (+ `global_net`), PRIVATE in `discrete_pin`; then `finish`, `mark_analog_reads`, `sample_numbers`, `InstanceBinding::into_plans`/`site_bindings`. The former per-instance `Bind` is `InstanceBinding`. The 4 other free functions: `encode` → `ParamValue::encode`, `bind_error` → `Bind::error`, `create` → inlined into `Bind::instance` (`Handle::create`), `analog_pins` → `InstanceBinding::analog_pins`.
- [x] Gate check passes: Quick, and `cargo test -p piperine-api`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): binding one method per pin role`

---

### T84: The analyses' helpers have owners

**What**: The 22 free functions of `solver/src/analyses/*.rs` and `solver/src/{core,protocol}/*.rs` (`solve_dense`, `dominant_monodromy_magnitude`, `restamp_jacobian`, `crossing_estimate`, the error builders) become methods of the solver type of their file (F10).
**Where**: `crates/piperine-solver/src/analyses`
**Depends on**: T83
**Reuses**: findings.md §1.2 F10
**Requirement**: CC-04
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the free-function allowance
  - Fix round 1 (P11-3): the long-function rows of this task's files are closed by splitting, each by verbatim extraction: `AdjointSolver::solve` (`transpose_solve`, `parameter_derivatives`), `NoiseSolver::solve` (`contributions`), `PssSolver::solve` (`starting_step`, `check_orbit_repeats`, `finite_difference_jacobian`, `update_jacobian`), `ParamStampCollector::diff_residual` (`tally`, `row_contributions`, with `StampPosition`) and `collect_device` (`requested_net`, `analytic_stamps`), `SpSolver::new` (`validate_ports`, `resolve_ports`), `Protocol::transient_loop` (`stop_tick`, `plan_step`, `attempt_step`, `run_step_instant`, `refuse_rejections`, `deliver_outcome`). No row of these remains.
- [x] Gate check passes: Quick, and `cargo test -p piperine-api`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): each analysis owns its numeric helpers`

---

### T85: `transient/` by responsibility

**What**: `solver/src/analyses/transient.rs` (2 012 lines, 17 types) splits into `transient/{options,system,step_control,scheduled_sets,attempt}.rs`; `TransientSolver::solve` (210 lines) reads as its stages (G7).
**Where**: `crates/piperine-solver/src/analyses/transient`
**Depends on**: T84
**Reuses**: findings.md §1.4 G7
**Requirement**: CC-02, CC-06
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] Every public path is unchanged; the transient and parity-baseline targets pass unedited
  - `transient.rs` stays the module root and re-exports every item at its old path (`Keep`, `Reentry`, `TransientAnalysisOptions`, `ScheduledSet`, `TransientSystem`, `UicClamp`; `DeviceRun`, `DeviceMark` crate-wide); it holds `TransientSolver`, its setup, recording and `solve`. `solve` reads as `reentry_point` → `scheduled_commits` → `check_reentry_binding` → `sides` → `run_protocol` (with `RunStart::enter` and `HostCommits::commit`) → `finish_solve`. `device_attempt` (110 lines) was re-keyed to `transient/attempt.rs`, and fix round 1 (P11-3) splits it (`refuse_exhausted_budget`, `target_time`) and deletes its row; `solve`'s row is deleted (no longer long). The allowance rows of the moved items are re-keyed to their new files with the same counts; the 11 undocumented rows of the file are deleted (the items are documented).
- [x] Gate check passes: Quick, and `cargo test -p piperine-api -p piperine-cli --test twins`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): the transient solver one file per responsibility`

---

### Phase 12 tasks: B11a The remaining merges

### T86: `piperine-lang` tests I: msl, pom, std

**What**: Merge the `msl_*` targets into `msl`, the `pom_*` into `pom`, the `std_*` into `std`; `design_of`, `diagnostics` and `snippet` exist once as methods of a `Checked` source fixture in `tests/support/`; `repoints/T86.tsv`.
**Where**: `crates/piperine-lang/tests`
**Depends on**: T68
**Reuses**: findings.md §3.8
**Requirement**: CC-12 (AC 3, AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] Every test keeps its name; the three targets open with a `//!` header
  - Annotation: `buck_example` (a hand-merged sibling with no target of its own in the design table) became the module `buck_example` of `pom`; `msl` holds 115 tests, `pom` 295 (with `buck_example`), `std` 71 = 481, the count of `#[test]` of the 20 former targets. `std/library.rs`'s two source-reading tests (`the_fixture_prelude_is_gone`, `no_pom_test_was_removed`) now walk the new directory layout; their assertions are unchanged.
- [x] Gate check passes: Ledger
  - Annotation: the `Checked` fixture's single `design_of`/`diagnostics`/`snippet` (the **What** line) belongs to the `types_*` files that define them (fourteen copies); it lands with T87, which merges those files, so the files are touched once.

**Tests**: integration
**Gate**: ledger

**Commit**: `test(lang): msl, pom and std targets merged`

---

### T87: `piperine-lang` tests II: types, elab

**What**: Merge the 30 `types_*` targets into `types_values`, `types_patterns`, `types_modules`, `types_analog`, `types_carriers`, `types_generics` (the directories of T70 to T75) and the 26 `elab_*` into `elab_values`, `elab_analog`, `elab_digital`, `elab_structure`, on the `Checked` and `Elaborated` fixtures; `repoints/T87.tsv`.
**Where**: `crates/piperine-lang/tests`
**Depends on**: T86
**Reuses**: T86
**Requirement**: CC-12 (AC 3, AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 15 targets in the crate (design.md's table); every test keeps its name
  - Annotation: the crate held 31 `types_*` and 27 `elab_*` targets, not the 30 and 26 of the text. `book` and `spec_codes` (named by no task) became modules of `spec_structure`, and `elab_buck` is the module `buck_converter` (its support module `buck` keeps the name). The plan counts them: msl, pom, std, six types, four elab, spec_structure, refusals = 15. Counts per target equal the `#[test]` count of their former files: types 88/56/72/69/80/88, elab 75/49/95/193, spec_structure 29.
- [x] Plan lowered to 15; Gate check passes: Ledger
  - Annotation: the one `Checked` fixture for `design_of`/`diagnostics`/`snippet` (T86's What) is not done here: the fourteen copies differ in signature (some return the source with the diagnostics, some take items and a body) and are free helpers of the files, so they close with T91 as methods of fixture types, together with every other helper.

**Tests**: integration
**Gate**: ledger

**Commit**: `test(lang): types and elab targets merged`

---

### T88: `piperine-parity` tests: 61 targets become 11

**What**: Merge the `source_*` targets by Part of the spec into `source_values`, `source_carriers`, `source_structure`, `source_behavior`, `source_execution`, `source_io`, `source_stdlib`, `source_host`; the twelve `parity_*` into `parity` (first check ngspice's per-twin caching survives one process; stop if a comparison would be skipped); `harness`, `boundary`; the 7 buck targets stay `test = false`; `repoints/T88.tsv`.
**Where**: `crates/piperine-parity/tests`
**Depends on**: T87
**Reuses**: findings.md §3.8
**Requirement**: CC-12 (AC 3, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] 11 default targets; every test keeps its name; `the_parity_oracles_are_not_reduced` passes
  - Annotation: the 62 targets of the plan were 41 `source_*`, 12 `parity_*`, `harness`, `boundary`, `backend`, `backends`, `bench`, `deviation`, `project`, `run_errors` and `twins`. `backend`, `backends` and `deviation` became modules of `parity`; `bench` and `twins` of `harness`; `project` and `run_errors` of `boundary`. Per-target tests equal the former files' counts: source 114/84/115/69/39/29/55/9, parity 57, harness 20, boundary 11. Three tests needed a path edit that changes no assertion: `harness::two_processes_share_one_cache` starts its writers with the module-qualified `--exact harness::a_process_that_writes_the_cache`, and the corpus guard reads `tests/parity/*.rs` (leaving out the backend, backends and deviation modules, which the `parity_*` file filter never covered).
- [x] `cargo test -p piperine-parity --test parity -- --nocapture` compares every twin with ngspice
  - Annotation: ngspice is installed; the only `SKIP` lines are the six tests that pass `Lookup::Skip` or print the skip line on purpose (`uic_rc`, `tran_rc`, `diode_rs`, three noise twins). The per-twin comparisons are not cached across tests, so one process changes nothing: 56 of 57 passed on the first full run, the one failure being the corpus guard's file filter above.
- [x] Plan lowered to 11; Gate check passes: Ledger
  - Annotation: `root-e2e`'s C16 Run line `--test 'parity_*'` became `--test parity`; two proof-ledger rows that recorded the targets `parity` and `source_io` as missing were deleted because those targets now exist.

**Tests**: integration
**Gate**: ledger

**Commit**: `test(parity): source targets by spec part, one parity target`

---

### T89: The Book is one target

**What**: The 23 `book_*` targets of the root become the target `book` with one module per chapter (Q11); `inventory.tsv`'s `covered_by` cells and every feature's `Run` lines follow through `repoints/T89.tsv`; `CLAUDE.md` says "one module per Book chapter".
**Where**: `Cargo.toml`
**Depends on**: T88
**Reuses**: findings.md §3.8; Q11
**Requirement**: CC-12 (AC 3, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The root has 4 default targets (`book`, `integrated`, `scenarios`, `host_ii`) and the 2 buck ones
  - Annotation: `book` holds 355 tests, the sum of the 21 chapters and the two guards (`inventory_guard`, `claims_guard`) it replaces; `book_buck` and `buck_scenarios` stay `test = false`. The Book inventory resolver learned `piperine/<target>::<module>::<fn>` for a root target whose path is a `main.rs`. `ROOT_TARGET_EXEMPTIONS` is empty now: the root of `book` names `piperine::`, so the two guard exemptions went with the two guard targets.
- [x] `every_row_names_an_existing_test` and `every_block_of_the_book_has_one_row` pass under `**Run book**`
- [x] Gate check passes: Ledger
  - Annotation: five proof-ledger rows that recorded `book` as a missing target or test were deleted because the target exists now.

**Tests**: integration
**Gate**: ledger

**Commit**: `test: the book's chapters are modules of one target`

---

### T90: A design proven twice is proven from source

**What**: Remove the four tests of `transpile`'s `commits` module whose twins in `parity`'s `source_commits` module run by default (`replace` rows in `repoints/T90.tsv`); keep every hand-built test whose source twin is a buck target or that reaches an IR form the front end cannot write (verdict `kept` with the form); record `parity_*` and `tests/scenarios.rs` as both kept (Q9).
**Where**: `crates/piperine-repository-guards/worklists/duplicate_tests.tsv`
**Depends on**: T89
**Reuses**: findings.md §3.3 T2
**Requirement**: CC-12 (AC 2, AC 5)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] Each removed test's proof rows name the source-level survivor
- [x] Gate check passes: Ledger
  - Annotation: the four tests (`two_commits_exchange_two_carriers`, `the_later_statement_wins`, `two_statements_make_a_pulse`, `an_unchanged_commit_fires_nothing`) were the whole of `transpile/tests/digital/commits.rs`, which went with them; their four worklist rows of `duplicate_tests.tsv` went because the names are no longer duplicated, and `ir-rust` C86 to C89 now run `piperine-parity --test source_execution` (`replace` rows of `repoints/T90.tsv`, applied by the tool). Kept with their verdicts: the hand-built twins whose source side is a buck target (`the_adc_commits_the_rounded_code_after_tconv` and the other rows still in the worklist) and `parity_*` (now the modules of `parity`) with `tests/scenarios.rs` as both kept (Q9, design.md).

**Tests**: integration
**Gate**: ledger

**Commit**: `test(transpile): drop commit tests the source run already proves`

---

### T91: No free helper, no path include, no `#[allow]` in any test

**What**: Close every remaining row of `no_free_helper_function_in_test_code`, `no_test_support_is_shared_by_path` and `no_allow_in_test_code` (lang, parity, transpile, api, cli, ir, plan, interp, root): each helper becomes a method of a fixture type (Q17).
**Where**: `crates/piperine-repository-guards/allowances`
**Depends on**: T90
**Reuses**: findings.md §3.5
**Requirement**: CC-12 (AC 4)
**Lane**: T
**Executor**: Sonnet

**Done when**:

- [x] The three allowances are empty for every crate
- [x] `no_crate_has_more_targets_than_its_plan` passes with the plan at design.md's table (73; phases 14 and 17 add one target each, raising it to 75)
- [x] Gate check passes: Quick for the crates the task touched

> Progress (executor, Opus): every crate is converted and committed (`refactor(tests): <crate> helpers become fixture types (T91 part)`); the three allowances are now empty for every crate (goldens are excluded from the test-helper guard by name, design.md). Departures: design.md, "Departures of T91". The plan table's total gains the row of `piperine-lang-fixtures` (1).

**Tests**: integration
**Gate**: quick

**Commit**: `test: every test helper is a method of a fixture type`

---

### Phase 13 tasks: B6c `Elaboration` split, `elab/` regrouped

### T92: `ElaborationState`: the elaborator's fields by concern

**What**: Partition the 37 fields of `Elaboration` into `ValueTables`, `FunctionTables`, `AnalogSites`, `DigitalTables`, `StructureTables` held by `ElaborationState`, and the 42 fields of `Scope` into `ValueScope`, `AnalogScope`, `DigitalScope`. No method moves.
**Where**: `crates/piperine-lang/src/elab/elaborator.rs`
**Depends on**: T76
**Reuses**: design.md "Splitting `Elaboration`"
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] `Elaboration` holds the state only; `Scope` has three fields; each table documents what it holds
  - Note: the field-to-table partition, and how T93 to T97 use it (the views, the accessors, the visibility set for their `git mv`), is design.md's T92 annotation under "Splitting `Elaboration`".
  - Note: the value table is `ExpressionTables`, not `ValueTables`: `types/value/tables.rs` declares that name and `no_bare_type_name_is_declared_twice` refuses a second. `consts` and `impls` sit at the root of `ElaborationState` with `design`, `types`, `builder` (was `ir`), `locator`, `overrides` and `diagnostics`. The `Scope` flag `analog` is `in_analog_code`, since `scope.analog` now names the `AnalogScope`.
  - Note: the tables are not in `elaborator.rs` (the Where line) but in one file per concern at the `elab/` root (`value_state.rs`, `function_state.rs`, `analog_state.rs`, `digital_state.rs`, `structure_state.rs`), which T93 to T97 move as `<directory>/state.rs`; `elab/analog/` and `elab/functions/` cannot exist before `analog.rs` and `functions.rs` move.
  - Note: two in-source tests of `elaborator.rs` read the fields that moved: `elaboration.frames`, `.ir` and `.diagnostics` are `elaboration.state.structure.frames`, `.state.builder` and `.state.diagnostics`, and the test module imports `Frame` and `ValueType`, which the file no longer imports. No assertion changed.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): the elaborator's state one table per concern`

---

### T93: `ValueLowering` and `elab/value/`

**What**: Move the files design.md lists into `elab/value/` and their methods to `impl ValueLowering`; `lower.rs` becomes `expressions.rs` and `lower_expr_unchecked` (213 lines) one method per expression family.
**Where**: `crates/piperine-lang/src/elab/value`
**Depends on**: T92
**Reuses**: T92
**Requirement**: CC-05 (AC 2), CC-06
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Elaboration` in `elab/value/`; goldens, twins and the Book inventory are byte-identical
  - Note: `lower.rs` held `Scope` and the helpers every concern reads (`typed`, `typed_local`, `typed_written`, `value_type`, `type_of`, `expr_origin`, `emit`, `stmt`, `refuse_silent_failure`, `peel_parens`, `is_trait_function`, `is_generic_impl_item`, and the `Repr` width lookups `with_hand_written_widths`, `level_count`, `hand_written_width`, `hand_written_arguments`, `continuous`, `continuous_kind`): they stay `&self` methods of `Elaboration` and `Scope` stays beside it, all in `elaborator.rs` (design.md, T93 annotation). `lower_expr_unchecked` is 64 lines after `lower_folded_expression`, `lower_unary`, `lower_binary`, `lower_folded_if`, `lower_if`, `lower_field_expression`, `lower_method_expression`, `lower_numeric_method`, `lower_literal`, `lower_block_expression`, `lower_cast` and `lower_decided_match` took the arms; it keeps a verdict of `kept` (an exhaustive match over `ExprKind`).
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): value lowering owns its methods`

---

### T94: `FunctionLowering` and `elab/functions/`

**What**: The same for functions, variants, instances, handles and event functions.
**Where**: `crates/piperine-lang/src/elab/functions`
**Depends on**: T93
**Reuses**: T92
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Elaboration` in `elab/functions/`
  - Note: `functions.rs` is `functions/declarations.rs` (a module `functions/functions.rs` would repeat its directory) and `event_functions.rs` is `functions/events.rs`. Eight `&self` helpers that `Instance::name`, `is_inlined` and `instance_substitution` read from shared code stay on `Elaboration` in `elaborator.rs`: `impl_qualified_name`, `nature_target_name`, `trait_arguments_suffix`, `closure_owner_name`, `closure_ordinal`, `instance_substitution`, `callable_type`, `takes_handle` (design.md, T93 annotation).
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): function lowering owns its methods`

---

### T95: `AnalogLowering` and `elab/analog/`

**What**: The same for the 16 files of the analog block (contributions, selectors, `ddt`, `delay`, `noise`, `ddx`, expansion, symbolic, unroll, session, inflow, signal flow, node choice, nature, host sources).
**Where**: `crates/piperine-lang/src/elab/analog`
**Depends on**: T94
**Reuses**: T92
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Elaboration` in `elab/analog/`
  - Note: `analog.rs` is `analog/blocks.rs` (a module `analog/analog.rs` would repeat its directory). Seven read-only queries the shared `&self` code reaches stay on `Elaboration` in `elaborator.rs`: `assignment_reads`, `read_bindings`, `let_initializer`, `block_declaring`, `conditions_of`, `quantity_role`, `module_exprs`, `body_exprs`.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_behavior`
  - Note: no `source_behavior` target exists (merged into the `source_*` targets by an earlier phase); the analog `source_natures`, `source_derivative`, `source_delay`, `source_noise`, `source_partial`, `source_environment`, `source_limexp` and `source_reach` ran in its place, 8 targets, all green.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): analog lowering owns its methods`

---

### T96: `DigitalLowering` and `elab/digital/`

**What**: The same for the 14 files of carriers, elements, drives, loops, events, reactions, records and resolvers.
**Where**: `crates/piperine-lang/src/elab/digital`
**Depends on**: T95
**Reuses**: T92
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Elaboration` in `elab/digital/`
  - Note: `concrete_implementation` (read by `resolved_plans` from `&self`) stays on `Elaboration`, and `sub_scope` (the copy of a `Scope`) is `Scope::sub_scope` in `elaborator.rs`.
- [x] `IrBuilder::body_data` (`crates/piperine-ir/src/build.rs`) returns `Result<_, BuildError>` instead of panicking on an out-of-range body id, and the ~22 builder methods behind it and the elab callers (`carriers`, `resolvers`, `body`, `children`) propagate it as `Elaboration::internal_error`, the way T55 did for the other six sites (owner of T26's and T55's open box; coordinator decision, user AFK, pending review)
  - Note: done after the coordinator's decision of 2026-11-28 (user AFK, pending review).
  - Note: the 22 builder methods return `Result<_, BuildError>` (new variant `BodyOutOfRange`). The 27 callers in `elab/` report `P0004` through `Elaboration::built`; the call sites of test and fixture code (345: piperine-ir 113, piperine-plan 80, piperine-transpile 75, piperine-ir-fixtures 40, piperine-interp 34, piperine-parity 2, piperine-api 1) take `.expect("a body this builder handed out")`; no assertion, test name or behaviour changed.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_carriers`
  - Note: no `source_carriers` target exists; `source_carrier_arrays`, `source_events`, `source_commits`, `source_logic`, `source_aggregates`, `source_handles` and `source_implicit` ran in its place.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): digital lowering owns its methods`

---

### T97: `StructureLowering` and `elab/structure/`

**What**: The same for body, children, placement, bundles, generation, generic bodies, templates, structural params, hoisting, the three `reach` files and override text; the two `#[allow(clippy::too_many_arguments)]` of `generation.rs` become a parameter object.
**Where**: `crates/piperine-lang/src/elab/structure`
**Depends on**: T96
**Reuses**: T92
**Requirement**: CC-05 (AC 2), CC-06
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] No `impl Elaboration` in `elab/structure/`; no `#[allow]` in `crates/piperine-lang/src`
  - Note: `place.rs` is `structure/placement.rs`; `reach/` moved whole to `structure/reach/`. The read-only queries that shared `&self` code reaches stay on `Elaboration` in `elaborator.rs`: `frame_bindings`, `implicit_ordinals`, `generation_loops`, `hoisted_callee`, `body_let_value`, `is_hoisted`, `is_value_input`, `placed_module`, `is_module_param`, `template_array_length`. The two `#[allow(clippy::too_many_arguments)]` became `GenerationRange` (`expand_range`) and `GeneratedLet` (`generated_let_level`); the guard row of `allow_attributes.tsv` is deleted.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_structure`
  - Note: no `source_structure` target exists; `source_modules`, `source_generation`, `source_generic_modules`, `source_nested_reach`, `source_reach`, `source_bundles` and `source_templates` ran in its place.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): structure lowering owns its methods`

---

### T98: `ConstEval` by value family

**What**: `elab/consts.rs` (1 073 lines) becomes `consts/evaluator.rs` holding the entry and the dispatch; each value family's methods live in its file of `consts/` (G3); `consts/composite.rs` (977 lines) splits by aggregate kind.
**Where**: `crates/piperine-lang/src/elab/consts`
**Depends on**: T97
**Reuses**: findings.md §1.4 G3
**Requirement**: CC-06
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `ConstEval` stays one type; every `impl ConstEval` is below `elab/consts/`
  - Note: `ConstEval` is declared in `consts/evaluator.rs` and every family file is below `consts/evaluator/` (the `impls_away_from_their_type` guard takes an `impl` as with its type when it is in the declaring file or below the directory that file opens, so the families sit under the file that declares the type, and `consts/mod.rs` stays a 35-line list). `evaluator.rs` holds the module doc, the struct, the constructor, the readers of its state and `fold`; `Bindings` is `consts/bindings.rs`, `ConstFault` and `Exit` `consts/faults.rs`. The methods that were in the 1 084-line file moved to the family files: `literal`, `real`, `boolean`, `unary`, `binary`, `known_binary`, `integer_binary`, `cast` to `numbers.rs`; `call`, `apply_function`, `instantiation_substitution` to `control.rs`; new `methods.rs` (`method`, `encoded_levels`, `known_method`) and `names.rs` (`path`, `body_let`, `body_let_value`, `is_trait_item`). `composite.rs` (978 lines) is 170 and the aggregate kinds have `aggregates.rs`, `comparison.rs`, `options.rs`, `patterns.rs`, `places.rs`, `sequences.rs`. `consts/imported.rs`, the only `impl Elaboration` of the directory, is `value/imported.rs` of `ValueLowering`; `bind_param`, `imported_tree`, `key_text` and `tree_text`, which `&self` code reads, stay on `Elaboration`. One test edited: `tests/elab_generics.rs::the_elaborator_reads_types_only_through_the_substitution` named the file `elab/consts.rs`; it names `elab/consts/` and `elab/consts/evaluator.rs` now, the assertions unchanged.
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): the constant evaluator one file per value family`

---

### T99: `Elaboration` keeps the pass order

**What**: `elaborator.rs` holds `Elaborator`, `Elaboration::run` and the pass order; the allowance row of `Elaboration` is deleted; `elab/`'s rows of `long_functions.tsv` have verdicts.
**Where**: `crates/piperine-lang/src/elab/elaborator.rs`
**Depends on**: T98
**Reuses**: T92
**Requirement**: CC-05 (AC 2), CC-06
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `an_inherent_impl_lives_with_its_type` passes with no row for `Elaboration` or `ConstEval`
- [x] `elab/` holds 3 files at its root and 6 directories, as design.md's map
  - Departure (design.md, T99 annotation): `elab/` holds `elaborator.rs`, `mod.rs` and seven directories; `origin.rs` and `diagnose.rs` are below `elaborator/` with the shared helpers (`emitted.rs`, `typing.rs`, `naming.rs`, `queries.rs`, `imports.rs`), `Scope` and `ElaborationState`, so no `impl Elaboration` is away from its type. `elaborator.rs` is 291 lines. The 19 `long_functions` rows of `elab/` have verdicts: `lower_path` was split (`lower_param_path`, `lower_carrier_path`, `lower_binding_path`, 49 lines now) and its row deleted; `lower_option` lost its path, checked-arithmetic and `if` arms (209 to 128 lines); 18 rows are `kept` with a reason.
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `refactor(elab): the elaboration is its pass order`

---

### Phase 14 tasks: CC-11 ground: how the compiler finds a `std` item

### T100: Contract: what `std` can declare today

**What**: For each form design.md "What `std` must be able to write" lists (an inherent `impl` on a primitive type, `extern "intrinsic"` on a method and on a module, a trait with default type parameters, a generic method with an `Fn` bound, a trait bound satisfied by the compiler), write one acceptance test in the new target `std_declarations` that declares it in a `std`-like crate; record on the Handoff each form as *checks today* or *missing*, and for each missing one the task below that implements it as a general form. Also record §19 rule 11's exact set of field types and check each is a `Repr` type or `str` (what `RecordValue` is implemented for).
**Where**: `crates/piperine-lang/tests/std_declarations.rs`
**Depends on**: T91, T99
**Reuses**: findings.md §2.2, last paragraph
**Requirement**: CC-11 (AC 1)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] One test per form, passing or asserting today's refusal by its code, each named on the Handoff; the target plan of the crate rises by one, named in the commit body
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(lang): which declaration forms std can write today`

---

### T101: `LanguageItems`

**What**: Add `LanguageItem` and `LanguageItems` (design.md): each `std` item the compiler gives meaning to is found once, by its `std` path, at resolution. First users: the five intrinsics (`parse_table`, `parse_hex`, `matches_bits`, `logic`, `table_model`) and `Logic`, in place of `types/intrinsic.rs:30-40`'s `(namespace, name)` strings and the scan of `:123-130`.
**Where**: `crates/piperine-lang/src/pom/language_items.rs`
**Depends on**: T100
**Reuses**: `extern "intrinsic"` (§3 rule 10)
**Requirement**: CC-11 (AC 2)
**Lane**: single
**Executor**: Opus

**Done when**:

- [x] `a_shadowed_intrinsic_is_the_models_own_function` and `a_std_without_a_language_item_is_an_internal_error` pass in `std_declarations`
  - Note: a third test, `every_language_item_is_found_in_the_embedded_std`, proves each item's `std` path finds its declaration in the embedded `std` (a renamed or moved item fails it). `StdCrate` gained `with_namespace(name, text)` (a `std` namespace file beside the prelude). Departure (design.md, "LanguageItems: departure of T101"): `LanguageItems::of` finds the items a `std` declares and does not fail; `P0004` is reported where the compiler needs an absent item (`Checker::missing_language_item`), because the test designs build a `std` of a prelude alone and must stay clean. The refusal row "`logic` without the standard library's `Logic`" (`AnalogForm::LogicWithoutStandardLibraryLogic`, P0001) is that `P0004` now and left the table.
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `feat(lang): language items found by their std declaration`

---

### T102: The prelude-declaration guard, as a ratchet

**What**: Add to `std_declarations`: `every_builtin_is_declared_in_std` (allowance: today's `BUILTINS` rows outside the primitive list of S17), `no_std_item_is_found_by_its_spelling` (allowance: the string comparisons of findings.md §2.1, by file and count), `every_method_of_appendix_h_is_declared_in_std` (allowance: the 75 catalogue rows), `every_kept_special_case_has_its_written_reason` (S10, S17 to S20, each a doc comment in `std` naming the reason).
**Where**: `crates/piperine-lang/tests/std_declarations.rs`
**Depends on**: T101
**Reuses**: T6's `Allowance`
**Requirement**: CC-11 (AC 1, AC 2)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] The four tests pass under `**Run stddecl**`; each fails on a new builtin row, a new string comparison or a stale allowance row
  > Note: the mandated name `every_method_of_appendix_h_is_declared_in_std` is `every_method_of_the_appendix_catalogue_is_declared_in_std` in the tree, and the planted test is `a_missing_catalogue_declaration_is_found`: the single letter `h` is not a word the naming guard accepts, and a glossary row for it would clear unrelated names (P14-2).
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(lang): builtins must be declared in std`

---

### Phase 15 tasks: B7 Declare what exists I: traits, core, carriers

### T103: `std/traits.msl`

**What**: Declare `Repr` (with `WIDTH`, `encode`, `decode`), `PartialEq`, `Eq`, `PartialOrd`, `Ord`, `Default`, `Debug`, `Hash`, `From`, the six operator traits and `Resolve` as the spec prints them; the checker reads each signature from the declaration (`types/operators.rs:195-210`, `bounds.rs:266-376`, `generics.rs:163-172` lose their name tables); 19 `BUILTINS` rows leave; Appendix H.8 and H.10 say "declared in `std`" (S8).
**Where**: `crates/piperine-lang/std/traits.msl`
**Depends on**: T102
**Reuses**: T101
**Requirement**: CC-11 (AC 2, AC 3)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] The trait rows leave the guard's allowances; `#[derive]` and operator `impl`s of every corpus check as before
  - Note: the 16 `Trait` rows and the 3 `Member` rows left `BUILTINS` and `builtins_not_declared_in_std.tsv` (51 to 32); the spelling allowance fell from 290 comparisons in 68 files to 241 in 57. `piperine-lang` 1459 tests green, goldens, twins and the Book unchanged. Departures: design.md, "Departures of T103" (29 language items, not 19: the three `Repr` members and ten trait functions; `impl`s of a library trait follow §3.7; `Self` in a trait is the implementing type; the test `std`s gain the traits through `PomSource::with_traits` and `StdCrate::with_traits`; Part VII §22.7).
- [x] `docs/spec/index.md`'s revision note names S8
  - Note: `index.md` had no revision note: §0.11 "Revision notes" is new, its first row S8.
- [x] Gate check passes: Golden
  - Note: build 0 warnings (`--workspace --all-targets`); `piperine-lang` + `piperine-lang-fixtures` 1466/0; `piperine-repository-guards` 122/0; `piperine-transpile --test golden` 7/0; `piperine-cli --test twins` 6/0; `piperine --test book` 357/0; `piperine-cli --test book` 18/0 (the Book tests of `piperine-lang` are `spec_structure`, in its run); `piperine-parity` 653/0.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): the library traits are declared in the prelude`

---

### T104: The bounds of the text parsers are traits

**What**: `pub trait TableRow` and `pub trait Integer` in `std/io.msl` carry the contracts that are comments today (`parse_table<Row: TableRow, …>`, `parse_hex<T: Integer, …>`); `types/intrinsic.rs:56-95`'s hand typing goes (S15).
**Where**: `crates/piperine-lang/std/io.msl`
**Depends on**: T103
**Reuses**: T101
**Requirement**: CC-11 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] A wrong row type is refused by the bound, with the code it had; §22.6.4 prints the bounds
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Done**: `TableRow` and `Integer` are `LanguageItem`s and bounds the core satisfies (`BoundCheck::core_text_element`: `f64` or a non-empty tuple of `f64`; the integer types); `parsed_array` reads the bound from the function's declaration, still `E0180`, message reworded ("needs an array of `TableRow` elements"). Part VII §22.6.4 fences the traits, rule 7, Index row; index.md row S15; Book table row.

**Commit**: `feat(std): the text parsers state their bounds`

---

### T105: `std/core.msl`: the functions of §14 and the enum `Analysis`

**What**: Declare `now`, `temperature`, `simparam`, `analysis`, `is_static`, `freq`, `gmin`, `source_scale`, `potential`, `flow`, `ddx`, `ac_stim` as `extern "intrinsic"` functions with §14's parameters (the probe parameter a `Probe` bound, the second node a trailing `Option`, the position class by the declaring module), and `pub enum Analysis { Dc, Transient, Ac, Noise }`; the prelude re-exports the type, not its variants. `Analysis::Dc` and `is_static()` work; the bare names and `analysis(Static)` still resolve until T106. The function rows of `CORE_ROWS` and the `match name` of `elab/analog.rs:174-200` go (S11, S7).
**Where**: `crates/piperine-lang/std/core.msl`
**Depends on**: T104
**Reuses**: T101
**Requirement**: CC-11 (AC 2, AC 3)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] The 11 function rows and the `Analysis` type row leave the allowances; `analysis(Analysis::Dc)` and `is_static()` lower to what `analysis(Dc)` and `analysis(Static)` lower to (one model written both ways gives identical generated Rust)
  - Note: `builtins_not_declared_in_std.tsv` 32 to 20 rows (the 11 `Fn` rows and `Type Analysis`); `std_items_found_by_spelling.tsv` 241 comparisons in 57 files to 212 in 54. `an_analysis_kind_written_with_its_enum_lowers_as_the_bare_name` (`std_declarations`) elaborates one model written both ways (`analysis(Dc)` .. `analysis(Noise)`, `analysis(Static)` against `analysis(Analysis::Dc)` .. `is_static()`) and compares the printed IR, the text the generated Rust is printed from. Departures: design.md, "Departures of T105" (three class namespaces `std::core`, `std::core::solve`, `std::core::analog`; `Callee::CoreFunction`; `E0457` kept for the core function names until T109; an `Option` phase of `ac_stim` is `P0001` at lowering).
- [x] Part IV §14 says each primitive is declared in `std::core`; the revision note names S11
  - Note: §14 says each `fn` of its table is declared in `std::core` (the modules, `settle` and `bound_step` are T107's); Part VII gains §22.8 (three fences, a Sources row, six Index rows, twelve rows of the engine table); `index.md` §0.11 row S11.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_behavior`
  - Note: build 0 warnings (`--workspace --all-targets`); `piperine-lang` + `piperine-lang-fixtures` 1467/0; `piperine-repository-guards` 122/0; `piperine-transpile --test golden` 7/0; `piperine-cli --test twins` 6/0; `piperine --test book` 357/0; `piperine-cli --test book` 18/0; `piperine-parity` 653/0 (`source_behavior` 84/0 among them).

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): the core functions and the analysis enum are declared`

---

### T106: An analysis kind is written `Analysis::Dc`; `Static` is `is_static()`

**What**: Rewrite every bare `Dc`, `Transient`, `Ac`, `Noise` to `Analysis::Dc`, … and every `analysis(Static)` to `is_static()`: `std` (7 lines of `analog.msl` and `monitor.msl`), the `.msl` corpora (29 lines in all), the Rust test strings (60 lines), the spec (53 lines; §11.1 and §14.4 say the variants are written with their enum and `Static` is not an analysis) and the Book (3 lines, `inventory.tsv` fingerprints following); delete the five bare variant rows of `BUILTINS`, so a bare name no longer resolves (spec Assumption 16). A model that wants the short names imports them itself.
**Where**: `crates/piperine-lang/src/pom/builtin.rs`
**Depends on**: T105
**Reuses**: T105
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `an_analysis_kind_is_written_with_its_enum` passes under `**Run stddecl**`: `analysis(Dc)` is the ordinary unresolved-name error, `analysis(Analysis::Dc)` checks, and `use std::core::Analysis::*;` brings the bare names back in the file that writes it
  - Note: the test replaces T105's `an_analysis_kind_written_with_its_enum_lowers_as_the_bare_name` (a bare `Dc` no longer elaborates, so there is nothing to compare against): it checks the three spellings (`Analysis::Dc`, a bare `Dc` refused, `use std::core::Analysis::*;` then `Dc`) and that the imported and the written spelling print the same IR. `builtins_not_declared_in_std.tsv` 20 to 15 rows (`Variant` Dc, Transient, Ac, Noise, Static); `std_items_found_by_spelling.tsv` 212 comparisons in 54 files to 206 in 54 (`blocks.rs` 9 to 5, `analog.rs` 5 to 4, `continuity.rs` 2 to 1). `analysis_call`, `names_static`, `analysis_kind` read the declaration only; `analysis` is pure, a function that reads only it is not solve-reading (spec §3 table).
- [x] `grep -rnE 'analysis\((Dc|Transient|Ac|Noise|Static)\)'` over the tree finds nothing; twins, goldens and every parity source target are byte-identical
  - Note: the sources rewritten are `std` (`analog.msl`, `monitor.msl`), the `.msl` corpora, the Rust test strings, `docs/spec`, `docs/book/content.html`, `README`/`GAPS.md`; what is left by the grep is `.specs/` (history, not rewritten) and the printed IR of the intermediate representation, which keeps `analysis(Dc)`/`analysis(Static)` as its own text (`piperine-ir`, `piperine-interp` assertions of the printed form). Twins, goldens and the parity source targets pass unchanged.
- [x] The revision note names S7; `every_block_of_the_book_has_one_row` passes
  - Note: `index.md` §0.11 row S7; Part IV §11.1.1 and §14.4, Part VII §22.8 (rule 5 removed), `docs/pom/resolution.md`; one Book block changed (`modules#7`, its fingerprint in `tests/book/inventory.tsv`).
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity -p piperine-api`, `cargo test -p piperine --test book`
  - Note: build 0 warnings (`--workspace --all-targets`); `piperine-lang` all targets ok; `piperine-repository-guards` ok; `piperine-lang-fixtures` ok; `golden` 7/0; `twins` 6/0; `piperine --test book` 357/0; `piperine-cli --test book` 18/0; `piperine-parity`, `piperine-api`, `piperine-transpile`, `piperine-plan`, `piperine-ir`, `piperine-interp` ok.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): analysis kinds are written with their enum`

---

### T107: `std/core.msl`: the core modules, `settle`, `bound_step`

**What**: Declare `ddt`, `delay`, `limit`, `noise`, `cross`, `at` as `extern "intrinsic"` modules, the event `settle`, and `bound_step(dt: f64)` as an intrinsic function of the analog class; the parser's two peeks for `bound_step` (`parser/msl.rs:298`, `check.rs:378`) and `BuiltinKind::Statement` go (S11, S12).
**Where**: `crates/piperine-lang/std/core.msl`
**Depends on**: T106
**Reuses**: T105
**Requirement**: CC-11 (AC 2, AC 3)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The 8 rows leave the allowances; `E0404`'s cases are refused by the function-class rule with their code
  - Note: `builtins_not_declared_in_std.tsv` 15 to 7 rows (`Module` ddt, delay, limit, noise, cross, at; `Event` settle; `Statement` bound_step); `std_items_found_by_spelling.tsv` 206 comparisons in 54 files to 186 in 47. `bound_step` in a reaction or a `fn` is the class rule's `E0450` (`bound_step_out_of_analog_is_refused_by_its_class_e0450`, `types_analog`); in a module body any expression statement is `E0404` (`behavior_statements_in_a_module_body_are_e0404` keeps its row). The parse rows of `bound_step` (`E0121` in a `fn`, `E0404` in a reaction) left `msl/errors.rs`. `LanguageItem::PATHS` 57 to 66; the intrinsics 17 to 25; `std` namespaces 12 plus 3 nested (`core::structure` new); prelude re-exports 13 to 14. Renamed tests (repoint map `repoints/T107.tsv`): `builtin_instance_names_its_primitive` to `a_core_module_instance_names_its_std_declaration`, `an_extern_intrinsic_module_is_refused_p0001_where_it_is_used` (the T100 row above) to `an_extern_intrinsic_module_places_when_it_is_a_core_module`; the dangling ledger row of `msl-stdlib` C90 (T106) is repointed to `transient_is_the_kind_and_tran_the_module` and its `proof_ledger.tsv` row is gone.
  - Departure (user decision 2026-11-29): `settle` is `pub extern "intrinsic" fn settle() -> Event;`, written `on settle()`; every source, corpus, test string, Book listing and spec text moved, outputs unchanged; the bare `settle` as an `on` head is `E0430` (`a_bare_settle_is_a_function_and_no_event_e0430`, `types_analog`). The other decisions (the `{}` body form of an intrinsic module, `limit`'s `F: Fn(f64, f64) -> f64`, `CoreFunctionClass::Structure`, the general module-body `E0404`) are design.md "Decisions of T107".
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_behavior`

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): the core modules and bound_step are declared`

---

### T108: Carrier methods are declared; `rise` and `fall` compile from their source

**What**: `impl<T: Repr> Bit<T>` in `std/carriers.msl` declares `changed` and `prev`; `others` and `inflow` are declared on their bound; `Bit::rise` and `Bit::fall` compile from the bodies `std/values.msl:18-38` writes, and `Builtin::Rise`/`Fall`, `rise_guard`/`fall_guard` and the refusal of `types/call.rs:320` go (S13, S14). If `others` or `inflow` cannot be given by a bound, the task stops on that item and writes its reason in the allowance.
**Where**: `crates/piperine-lang/std/carriers.msl`
**Depends on**: T107
**Reuses**: T101
**Requirement**: CC-11 (AC 1, AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The 4 method rows leave the allowances or carry a written reason; a model's own `rise` on its nature runs
  - Note: S14 is done: `rise` and `fall` compile from the bodies of `std/values.msl` (inlined as any method returning `Event`); `Builtin::Rise`/`Fall`, `stdlib_builtin`, the six guard functions, `ValueForm::MethodDefinedByProjectCheckerKnowsOnly` and `AnalogForm::MethodOnBitItIsEdgeOf` are deleted; `a_model_may_write_its_own_rise_on_its_own_nature` (`elab_digital`). `std_items_found_by_spelling.tsv` 186 comparisons in 47 files to 182 in 47; `unswept_count.txt` 500 to 498. `Bit<u8>.rise()` is now `E0180` (the receiver does not fit `impl Bit`), where it was `P0001`.
  - Departure: S13 stops. `changed`, `prev`, `others` and `inflow` keep their four `BUILTINS` rows (`builtins_not_declared_in_std.tsv` stays at 7), with the reason written at the rows (`pom/builtin.rs`) and in design.md "Decisions of T108" 3: `extern "intrinsic"` on a method is `P0001` until T112, an `impl Bit<T>` would take `changed`/`prev` from every other nature, from params and from array elements, and no bound in the tree gives `others`/`inflow` to a resolved carrier or a node port.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_carriers`

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): carrier methods declared, rise and fall compiled`

---

### T109: One shadowing rule

**What**: A core name declared in `std` shadows like any prelude name; `E0457` narrows to `gnd`, `Nature` and `str` (`part_ii_carriers.md:438`, `part_iv_behavior.md:796`); `pom/builtin.rs:190` `is_core_primitive` goes (S16).
**Where**: `crates/piperine-lang/src/pom/builtin.rs`
**Depends on**: T108
**Reuses**: T105
**Requirement**: CC-11 (AC 3)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `a_model_may_declare_its_own_ddt` passes in `std_declarations`; the Book's `E0457` listing follows; the revision note names S16
  - Note: `Scopes::core_primitive_names`, the `!in_std` special case and `pom/builtin.rs::is_core_primitive` are gone; `E0457` is the three names `CORE_NAMES` of `pom/resolve/scopes.rs` (`gnd`, `Nature`, `str`) and every other item of a model shadows the library's by the one rule (§3.4.8, a model item over a glob import). Spec: Part IV §14 rule 1 and the `E0457` row, Part VII §22 rule 3, `docs/pom/resolution.md` (prose, error table, doctest). Book: the `E0457` row of the error table of chapter 13 writes `fn gnd() { … }` (was `fn ddt`), and says the core primitives of `std::core` can be replaced; the claim texts are unchanged, so the inventory ids are. Tests: `core_name_redefined_is_e0457` to `a_model_item_named_like_a_core_primitive_of_std_shadows_it` and `continuation_variable_redefined_is_e0457` to `a_continuation_variable_of_a_model_shadows_the_core_one` (`pom/resolve.rs`, repoint map `repoints/T109.tsv`); `e0457_a_core_name_cannot_be_redefined` and `a_name_of_yours_hides_the_library_but_not_the_core` (Book) now redefine `gnd`. `std_items_found_by_spelling.tsv` 182 comparisons in 47 files to 179 in 46; `LanguageItem::is_core_primitive`, test-only after this, is gone (its two test readers ask `is_core_function() || is_core_module()`); `free_functions.tsv` loses `is_core_primitive`.
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `feat(lang): core names shadow like any prelude name`

---

### Phase 16 tasks: B7 II with B8 (b), (c): `Range`, `Iterator`, `Option`, the method catalogue

### T110: `Range<T>` and `Iterator<T>` are named

**What**: `extern "intrinsic"` may mark a `struct` (§3 rule 10, Appendix B); `std/sequences.msl` declares `Range<T>` and `Iterator<T>`; `a..b` has type `Range<T>` and `iter()` returns `Iterator<T>`; H.9 loses the unnameable types; naming them gives no new position (S5).
**Where**: `crates/piperine-lang/std/sequences.msl`
**Depends on**: T109
**Reuses**: T101
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] `option_range_and_iterator_are_std_declarations` (its range and iterator halves) passes under `**Run stddecl**`
- [x] A struct expression of either type and a parameter of either type are refused by name
  - Note (departure, design.md "Decisions of T110" 2): the parameter, and every other position a model writes the type in, is `P0001` with the existing form of the rule a range or an iterator lives by ("a range/an iterator that is not ... written where it is used or bound by a `let`"); the struct expression is `E0186`.
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): ranges and iterators have named types`

---

### T111: `Option` is a `std` enum

**What**: `std/option.msl` declares `pub enum Option<T> { None, Some(T) }`; `?`, a left-out trailing parameter and the implicit `Some` name the declaration through `LanguageItems`, which maps it to the existing representation at one place; the 3 `BUILTINS` rows go; Appendix H.4 and §1 follow (S6). The IR does not change.
**Where**: `crates/piperine-lang/std/option.msl`
**Depends on**: T110
**Reuses**: T101
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] `option_range_and_iterator_are_std_declarations` passes whole; reflection lists `Option` as a `std` item
- [x] Transpile goldens and twins byte-identical
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): option is an enum of the library`

---

### T112: `std/numbers.msl`: the scalar methods

**What**: Declare the 32 methods of `f64`, the 13 of the integers (the signed-only rows under the `Int<N>` impl) and the 2 of `bool` as `extern "intrinsic"` methods; method lookup is the ordinary one and `IntrinsicBinding` maps each declaration to its `ir::Method` (S4).
**Where**: `crates/piperine-lang/std/numbers.msl`
**Depends on**: T111
**Reuses**: T101
**Requirement**: CC-11 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] 47 catalogue rows leave the allowance; `Lookup::Uncatalogued` for these receivers is the ordinary "no method" error with its code
  - Note (departures, design.md "Decisions of T112"): `extern "intrinsic"` on a method is the general form of §3 rule 10 (an intrinsic method with no language item stays `P0001` at its call); the 58 declarations (the 11 shared integer rows in both `impl<const N: usize> UInt<N>` and `Int<N>`) are language items of `ItemShape::Method`, found by `Crate::find` at `numbers::Type::method`; `IntrinsicBinding` sits in `types/callee.rs` beside `Method`, the row the elaborator already lowers; `then` and `then_some` are typed by their contract (`Method::is_typed_by_contract`), the 45 others from their signatures; `Float<N>` may name a const parameter (`Ty::GenericFloat`, §1 rule 5) so one `impl` serves the four float widths; the signatures write `Float<N>`/`UInt<N>`/`Int<N>` where Appendix H writes `Self` (the resolver gives `Self` of a family no width). Ratchets: Appendix H 75 to 28, spelling 149 in 34 files to 139 in 34, builtins 4.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_values`
  - Note: T108 stopped on four carrier methods and T112 owns closing them (coordinator decision, the user AFK, listed for review at T155): `changed`, `prev`, `others` and `inflow` stay `BUILTINS` rows until `extern "intrinsic"` on a method exists (this task). With it, T112 answers the two questions design.md "Decisions of T108" 3 leaves open (the `impl Bit<T>` that would take `changed`/`prev` from every other nature, from params and from array elements; a bound that gives `others`/`inflow` to a resolved carrier or a node port) and declares the four in `std/carriers.msl`; if no general bound exists, the rows are kept with a written reason and a user decision at T155, never left unowned.
  - Note (decision of T112, design.md "Decisions of T112" 7, for the user's review at T155): no general bound exists. A method is found by the type of its receiver's value; `changed`/`prev` belong to what the receiver is declared as (a carrier of any nature, a param, an element of an array of carriers; a local of the same type has neither), `inflow` to a node port, `others` to a resolved carrier, and no bound or `impl` of the language ranges over kinds of declaration. The four rows stay in `builtins_not_declared_in_std.tsv`, the reason written at the rows in `pom/builtin.rs`.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): scalar methods are declared in the library`

---

### T113: The methods of arrays, ranges, iterators and `Option`

**What**: Declare the 28 remaining rows of H.4 to H.7, the 14 typed from a payload or a closure as generic methods with an `Fn` bound (`map`, `filter`, `fold`, `any`, `all`, `zip`, `sum`, `then`, `and_then`, `unwrap_or_else`, …).
**Where**: `crates/piperine-lang/std/sequences.msl`
**Depends on**: T112
**Reuses**: T110, T111
**Requirement**: CC-11 (AC 2)
**Lane**: F
**Executor**: Opus

**Done when**:

- [x] `every_method_of_appendix_h_is_declared_in_std` passes with no allowance row
  - Note (departures, design.md "Decisions of T113"): the test is named `every_method_of_the_appendix_catalogue_is_declared_in_std` in the tree. The array methods are in `std/sequences.msl` beside the range and iterator methods (the design table put them in `numbers.msl`). Reversibility (H.7 rule 3) is not carried by a declared signature: `iter`, `enumerate` and `rev` join the 14 rows typed by their contract (17), the other 13 rows of H.4 to H.7 are typed from their signatures. Generic methods with an `Fn` bound are general (`a_generic_method_with_an_fn_bound_checks_and_elaborates`, checker and elaborator), the form the 12 closure rows are declared in. Ratchets: Appendix H 28 to 0, spelling 139 in 34 files to 111 in 33, builtins 4.
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity --test source_values`

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): sequence and option methods are declared`

---

### T114: The hidden tables go

**What**: `types/catalogue.rs` is deleted; `BUILTINS` holds the closed primitive set of S17 and `gnd`, each with a doc comment in `std` saying where its rules are; `types::Method`'s name table and the remaining string comparisons go; the guards are strict.
**Where**: `crates/piperine-lang/src/pom/builtin.rs`
**Depends on**: T113
**Reuses**: T103 to T113
**Requirement**: CC-11 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `every_builtin_is_declared_in_std` and `no_std_item_is_found_by_its_spelling` pass under `**Run stddecl**` with empty allowances
  - Departure (T114): the box cannot fully close. The four carrier rows (`changed`, `prev`, `others`, `inflow`) stay `BUILTINS` rows by the recorded T112 decision (design.md "Decisions of T112" 7), so `builtins_not_declared_in_std.tsv` holds exactly those 4; the spelling allowance is not empty (97 comparisons in 30 files remain, most of them not item names: the lexer, the parser, the printer) and only what T114 names is deleted. Both go to the user's review at T155.
  - Fix round 1 of phase 16, the tests that prove it: P16-1 `self_in_a_generic_impl_is_the_type_the_impl_is_written_for`; P16-2 `expect_is_typed_from_its_declared_signature`, `expect_with_a_message_elaboration_cannot_read_is_p0001` (repointed from the checker's, `repoints/T113.tsv`), `a_row_with_an_fn_bound_admits_a_closure_a_functions_name_and_a_closure_variable` (the checker), `a_row_that_takes_an_fn_runs_a_functions_name_or_a_closure_variable_as_a_closure_literal` (the elaborator), `every_row_typed_by_its_contract_agrees_with_its_declared_signature`; P16-3 and P16-7 `every_builtin_row_is_found_by_its_role_and_no_role_is_on_two_rows`; P16-6 `a_carrier_method_on_a_local_value_is_e0161_like_rise`.
  - Fix round 1 (P16-3): the spelling allowance is re-measured at 47 comparisons in 22 files (the guard no longer measures `src/msl/`, and the primitive rows, `Default::default`, `Nature` and `Fn` are read by role or language item); the rest are path keywords, attribute names and the like, for T155.
  - Note: the empty-allowance box depends on T112 closing the four carrier rows (`changed`, `prev`, `others`, `inflow`) T108 kept; if T112 keeps any with a written reason, that row is the one this box cannot clear and the stop goes to the user's review at T155.
- [x] `the_revision_note_names_every_special_case_removed` passes under `**Run specstructure**` for S3 to S16
  - Note: the test reads §0.11 for S1 to S8, S11 (and its modules row), S12 and S14 to S16 (S9 is spec-closure's, S10 and S17 to S20 are kept, S13 stopped at the four carrier rows) and checks every link of each row names a page and a heading; two links to `#2264-parse_table-parse_hex` (S3, S15) named no heading and now name `#2264-include_str-parse_table-parse_hex`.
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `refactor(lang): the builtin tables are the library's declarations`

---

### Phase 17 tasks: B8 (a) Named variadic, `emit`, the reserved streams, `include_str`

### T115: A named variadic parameter parses

**What**: `fn_param` gains `'..' IDENT ':' type`; a call's arguments gain `'..' IDENT`, and a named argument `name: value` or a bare identifier may be a field (design.md's grammar; the spelling is §3.2.4's, spec Assumption 13); the POM carries both; §3.2 and Appendix B.3 are amended with design.md's text. Until T116 the checker refuses the forms by name.
**Where**: `crates/piperine-lang/src/msl/parser`
**Depends on**: T102
**Reuses**: design.md "Named variadic parameters"
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `a_named_variadic_parameter_and_its_arguments_parse_and_print` passes in the new target `named_variadics` (round trip through the printer); the target plan of the crate rises by one
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Departures (T115)**: the spec's existing §3.2.11 (a call through an `Fn` bound is positional only) and §3.2.12 (evaluation order) are renumbered §3.2.16 and §3.2.17 so the named-variadic rules keep design.md's numbers §3.2.11 to §3.2.15; their citations follow. The checker's refusals are two `P0001` forms owned by `GAPS.md` L98 (`code-clarity` T116): "a named variadic parameter" and "a forwarded named variadic argument" (the Unswept count stays 500). `E0140` is not raised for a named argument of a function that declares a named variadic (it is a field, §3.2.12), and `E0142` ignores `..name`. Guards: glossary term `variadic`, target plan `piperine-lang` 17, `docs/pom/mapping.md` row `argument`, two `uncited_tests.tsv` rows.

**Commit**: `feat(msl): a named variadic parameter and field arguments parse`

---

### T116: A named variadic is typed

**What**: `std/records.msl` declares `RecordValue` (no supertrait; the core implements it for the `Repr` types and `str`, spec Assumption 14) and `RecordFields`; the fields of a call form an anonymous record type; §3.2.11 to §3.2.13 and §3.2.15 hold for every `fn`: last parameter, at most one, bounded by `RecordFields`; a named argument that names no optional parameter is a field, and a name that is an optional parameter binds it; a bare identifier is `name: name`; distinct names (`E0604`); each field's type implements `RecordValue`; `..name` forwards. Two new codes take the next free numbers.
**Where**: `crates/piperine-lang/src/types/value`
**Depends on**: T115
**Reuses**: T115; spec Assumption 14
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] `a_user_function_declares_and_calls_a_named_variadic`, `a_named_variadic_must_be_last_and_bounded_by_record_fields`, `a_bare_identifier_is_a_field_of_its_own_name`, `an_optional_parameter_wins_over_a_field_of_its_name`, `a_repeated_field_is_refused` and `a_field_type_must_implement_record_value` pass under `**Run variadics**`
  > Note: T100's §19 rule 11 check found that `()` is `E0112` today with no `Repr` row (§2 table), so it is outside `RecordValue`'s `Repr` types and `str`: give `()` a `Repr` of width 0 or refuse it as a field (T100 Handoff).
- [x] Gate check passes: Quick

**Departures (T116)**: `()` is refused as a field (`E0606`), not given a `Repr`: `RecordValue` is exactly the `Repr` types and `str` (spec Assumption 14), and a width-0 `Repr` would add a row to §2 and a layout to the IR for a field that carries nothing; `emit!` keeps its own rule 11 until T118 amends it. The two codes are `E0144` (a named variadic not last, or not of a type parameter of its function bounded by `RecordFields`; a second one is not last) and `E0145` (an argument in the field position that is neither `name: value` nor an identifier, and, beyond design.md's text, `..name` of a name that is no named variadic, followed by another argument or passed to a function that declares none, and a read of a named variadic other than `..name`, which §3.2.15 allows nowhere else). A field's type is held to `RecordValue` with `E0606` and a repeated name is `E0604` at every such call (§19's codes, so `emit` keeps them at T118). The record type is `Ty::Record` (fields in order, and the type parameter of a forwarded named variadic, which an instantiation's substitution replaces by its fields). `std/records.msl` is the new namespace `std::records` (Part VII's sources table, Appendix G S4, the Book's `core-std` part and cheat sheet; `the_chapter_has_a_part_per_namespace` counts 11). Until T117 the elaborator refuses a call of such a function (`P0001` "a call of a function that declares a named variadic", `GAPS.md` L98, owner T117).

**Tests**: integration
**Gate**: quick

**Commit**: `feat(types): named variadic parameters for every function`

---

### T117: A named variadic runs

**What**: A function with a named variadic is instantiated once per record type (§3.2.14, MD-81) and `..name` forwards its fields.
**Where**: `crates/piperine-lang/src/elab/functions`
**Depends on**: T116
**Reuses**: T116
**Requirement**: CC-11 (AC 1)
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] `a_user_wrapper_forwards_its_fields` passes under `**Run variadics**` (elaboration) and `a_user_wrapper_over_emit_writes_the_record` in `source_io` (a run, after T118)
  > The `source_io` half lands with T118, which gives `emit` its declaration.
- [x] Gate check passes: Golden

**Departures (T117)**: a function with a named variadic is never an IR function: a record type is no IR value, so each call's instance (`Types::instantiation`, the record type folded under the caller's substitution) is inlined where the call stands, as an emitting function is (§19 rule 10), its fields bound once to locals named `function.variadic.field` (a `str` field to its text) and a forwarded named variadic to the fields it was bound to (`DigitalScope::records`). §3.2.14 gains a resolution saying so. A field written twice once forwarded fields are in is `E0604` at elaboration (the checker cannot see a forwarded record's fields). A recursion through such a function is `E0126`, as through a handle function. A left-out optional parameter is left unbound, as `bind_inlined_arguments` leaves one. `GAPS.md` L98 is closed. Guards: `forwards` joins the dictionary (the test name the task gives), and the `long_functions.tsv` row of `lower_emit` is deleted (its field lowering moved to `record_field_value`).

**Tests**: integration
**Gate**: golden

**Commit**: `feat(elab): a named variadic is instantiated per record type`

---

### T118: `emit` is a function of `std`

**What**: `pub extern "intrinsic" fn emit<F: RecordFields>(stream: str, ..fields: F);` in `std/records.msl`, found as `LanguageItem::Emit`; it lowers to the record the `emit!` form lowers to; `std/io.msl` calls it; §19's syntax, rule 11 and `E0602` are amended. `emit!` still parses.
**Where**: `crates/piperine-lang/std/records.msl`
**Depends on**: T117
**Reuses**: T117
**Requirement**: CC-11 (AC 1, AC 3, AC 4)
**Lane**: K
**Executor**: Opus

**Done when**:

- [x] `emit_writes_the_records_it_wrote_before` passes under `**Run srcio**`: one model written both ways gives identical records and identical generated Rust
  > The two files (`tests/records/emit_bang.msl`, `emit_call.msl`) differ in their names and in one field's column, which only the source positions the generated comments name carry: the Rust is compared with the file name made one and the columns dropped; every other byte is identical.
- [x] Gate check passes: Golden

**Departures (T118)**: `emit` is the `std` function `pub extern "intrinsic" fn emit<F: RecordFields>(stream: str, ..fields: F)` in `std/records.msl` (`LanguageItem::Emit`, §22.9.2); the checker types a call of it as any named-variadic call and holds it to §19's site rules (`ModuleTyping::emit_call`, sharing `record_site` with `emit!`); the elaborator lowers it as `emit!` was (`lower_site`, shared), its stream the text of its first argument (`E0602` at elaboration otherwise) and its forwarded fields read from the locals the wrapper's call bound. Rule 11 is amended for both forms: a field's type implements `RecordValue` (`E0606`). **`RecordValue` widened (decision for the user's review):** a plain struct without `#[derive(Repr)]` was an `emit!` field before (`types_patterns` `composite_params_and_record_fields_type_check`), which T116's "the `Repr` types and `str`" would have refused, so by design.md's "stop if a type a record carries today is in neither group" and CC-09 the core also implements it for a struct, tuple, array or `Option` whose leaves are those types (the former rule 11 set, `is_plain_composite`), `()` alone excepted; `std/records.msl`, §22.7.1 and the Book say so; the T100 test `section_19_rule_11_field_types_are_repr_types_or_str` now writes a value of each kind in a reaction, both forms, and expects `E0606` for `()` only (it was vacuous: its `note` was never reached). The streams a function writes are `WrittenStream` (`Named`, or `Given` for an `emit` whose stream is a `str` parameter), `Types::emits` returning them; `types_analog/events.rs` reads them so. `E0603` for a `Given` stream that is `sim` or `checks` in `analog` is not checked at elaboration (T119's `ReservedStream` owns it). `repr_ok` lost its last use and is deleted. The Book's `core-std` part and engine table name `emit` (six engine items); Part VII §22.6's fences follow `std/io.msl`.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): emit is an ordinary function with a named variadic`

---

### T119: `finish` and `check` write the reserved streams

**What**: `std/io.msl` declares the intrinsics `finish(failed, msg)` and `check(kind, name, pass, margin)`; `fatal`, `require`, `cover`, `target` call them; the reserved-field table (`types/record.rs:44-55`) goes; the backends find the two streams by declaration through one `ReservedStream` of `piperine-ir` (A5); an `emit` to `sim` or `checks` is `E0603` (S2).
**Where**: `crates/piperine-lang/std/io.msl`
**Depends on**: T118
**Reuses**: T118
**Requirement**: CC-11 (AC 1, AC 3, AC 4)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `finish_and_check_are_the_writers_of_the_reserved_streams` passes under `**Run srcio**`; the texts `"sim"` and `"checks"` are in one file of `piperine-ir`
  > The second half is `the_texts_of_the_reserved_streams_are_in_one_file` (same target): it reads every `crates/*/src` file but the repository guards' up to its `#[cfg(test)]`.
- [x] Twins byte-identical
- [x] Gate check passes: Golden, and `cargo test -p piperine-api -p piperine-cli`

**Departures (T119)**: `finish(failed: Option<bool>, msg: Option<str>)` and `check(kind, name, pass: Option<bool>, margin: Option<f64>)` are `extern "intrinsic"` functions of `std/io.msl` (`LanguageItem::Finish`/`Check`, `LanguageItem::reserved_stream`), lowered by the elaborator as one site of `sim` or `checks` (`lower_reserved_call`): the arguments in parameter order, a parameter left out writing no field, `finish` also writing `finish: true` (`SiteField::Raised`). The reserved-field table and `is_reserved` are deleted; the field types are the parameters'. `ReservedStream` (`piperine-ir/src/reserved.rs`) spells the two names once; `api` (`record.rs`, `verdict.rs`), `parity` (`scenario/run.rs`) and `transpile` (`print/record.rs`) read it (`cli` has only test text). `emit` to `sim` or `checks` is `E0603` at the checker (a literal stream, either form) and at elaboration (a `Given` stream). Sites that wrote a reserved stream directly: `tests/fixes/finish.msl` `Idle` (two `emit!("sim", finish = false)`) — inexpressible now (`finish` always writes `finish: true`), so the two lines are gone and `IdleBench` still proves a run with no `finish` reaches its end; the lang fixtures `reads.msl`, `unreadable.msl`, `not_utf8.msl` and three Rust test strings now write the stream `notes`; `types_analog` `a_field_type_conflict_is_e0605` lost its three reserved-field rows (the table is gone) and gained `an_emit_to_a_reserved_stream_is_e0603`; `Book` `core_std` row `E0605 emit!("checks", name = 3)` is now `E0603` (its claim row `core-std~64ee891d` and test are replaced by `e0603_an_emit_to_a_reserved_stream_is_refused`). `std/io.msl` order is `finish`, `fatal`, `check`, `require`.. so Part VII's fences stay contiguous; the engine table and the Book's engine part count eight items. Goldens: none changed. Ratchet rows deleted: `std_items_found_by_spelling` (`types/module/record.rs`), `free_functions` and `undocumented_items` (`is_reserved`, `reserved_field`), and the `proof_ledger.tsv` row of this test.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): finish and check own the reserved streams`

---

### T120: The corpora call `emit`

**What**: Rewrite `emit!("s", a = b)` to `emit("s", a: b)` in the 65 `.msl` files (examples, twins' sources, parity models, e2e fixtures) and in the Rust test strings of every crate: the `!` goes and each field's `=` becomes `:`, found by the old production's spans, never by a textual replace, so no `=` inside a value is touched; a site that wrote `sim` or `checks` directly becomes `finish(..)` or `check(..)`, each listed in the commit body.
**Where**: `crates/piperine-parity/tests`
**Depends on**: T119
**Reuses**: T118, T119
**Requirement**: CC-11 (AC 3, AC 4)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `grep -rn 'emit!' --include=*.msl .` and the same over `crates/*/tests tests` find nothing but the parse-error tests of T122
  > Left for T121/T122 with their owners: `examples/rc/benches/step.msl` (the Book shows it file for file, so it moves with the Book's block), `tests/book/**` and `crates/piperine-cli/tests/book.rs` (they read the Book's text), `tests/msl/{parser,errors}.rs`, `pom/body.rs` and `std_declarations.rs`/`spec_structure/book.rs` (they test the production or the Book), the pair `records/emit_bang.msl`/`emit_call.msl` and `source_io/records.rs`'s comment (T118's equivalence proof).
- [x] No golden, twin output or expected record changes
- [x] Gate check passes: Golden, and `cargo test -p piperine-parity -p piperine-api -p piperine-cli -p piperine --test integrated`

**Departures (T120)**: the rewrite is a script over the old production's argument lists (a field is the identifier at nesting level one after a comma and its `=`; strings, `\"` and `//` skipped), run over 104 files (about 420 sites; no site wrote `sim` or `checks`, T119 having done those). Prose mentions in comments of the rewritten tests follow. Tests that checked a source over an *empty* standard library cannot call `emit` (a `std` function): `types_patterns` `a_closure_called_outside_its_class_is_e0122`, `types_values` `a_named_emitting_fn_where_emit_is_not_allowed_is_e0122` and `str_is_a_value_type_in_every_position` now check over `std`. Two expectations moved with the form: the E0604/E0605 snippets of `types_analog/events.rs` are the field as written (`a: 2.0`) and the value (`true`), and an `Event` written as a field in a reaction is read as a `bool` like any call argument (§13), so the 'an event is not a value' clause of `a_repeated_or_reserved_field_is_e0604` is gone.

**Tests**: integration
**Gate**: golden

**Commit**: `refactor: models and tests call emit as a function`

---

### T121: The Book and the spec's lists call `emit`

**What**: Rewrite the 98 Book lines (`emit("s", a: b)`) and the remaining spec mentions (`index.md:27,175`, Appendix B's tables and counts, Appendix C `:49,60`, Appendix G `:37`, Part VII §22.6); `tests/book/inventory.tsv` takes the new fingerprints; the Book's prose on "the one output statement" says "function".
**Where**: `docs/book/content.html`
**Depends on**: T120
**Reuses**: T120
**Requirement**: CC-11 (AC 3)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `every_block_of_the_book_has_one_row` and `every_row_names_an_existing_test` pass under `**Run book**`; no Book listing changes verdict
- [x] `the_revision_note_names_every_special_case_removed` passes for S1 and S2
  > Unticked by phase 17 verification (P17-7), re-ticked by T114: the test now exists (`spec_structure`, `structure.rs`) and passes for S1 and S2.
  > The test and the note's format are T114's (lane F) and do not exist on this branch yet: `docs/spec/index.md` §0.11 names S1 and S2 in a table (Id, special case, removed by, now), for T114 to adopt or reshape at the merge.
- [x] Gate check passes: Golden, and `cargo test -p piperine --test book`

**Departures (T121)**: besides the 107 Book lines and the spec's lists, T119 and T120's leftovers moved here: `examples/rc/benches/step.msl` with the two Book blocks that show it, the whole of `tests/book/**`, `crates/piperine-cli/tests/book.rs` and `spec_structure/book.rs`. Three Book rows changed code because the form did: `emit(\"hello\");` in a module body is no item (`E0900`; the `E0601` row is now `let x = emit(\"hello\");`), a stream that is not a string is `E0180` (was `E0602` with `emit!`), and a format-string field is `E0145`; `E0603` took the row of `emit(\"checks\", name: 3);`. 15 claim rows moved to the ids of their rewritten sentences, three were added or recoded (`values~bc5b0266`, `errors~39ba351d`, `values~39acb81d`), and the 28 block rows took their new fingerprints. Appendix B keeps the count of 60: `emit` stays construct 44 as a `std` function (kind `calls`, 3), the `!` forms row counts `include_str!` alone; T123 removes construct 45. `docs/pom/*.md`, which document `ExprKind::Emit`, stay for T122. `README.md` (its output section and its list of what runs) and `GAPS.md` L75 followed in phase 17's fix round.

**Tests**: integration
**Gate**: golden

**Commit**: `docs(book): emit is a function in the book and the spec`

---

### T122: The `emit!` production leaves

**What**: Delete the `emit!` production (`parser/expr.rs:240-300`, `item.rs:489`, `msl.rs:299`) and its AST node; `emit!(` is A.1 rule 4's parse error with the help "write `emit(…)`".
**Where**: `crates/piperine-lang/src/msl/parser`
**Depends on**: T121
**Reuses**: T121
**Requirement**: CC-11 (AC 1)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `a_bang_form_is_a_parse_error` passes under `**Run variadics**` for `emit!`
  > The test walks a list of bang forms (one now); T123 adds `include_str!` to it.
- [x] Gate check passes: Golden

**Departures (T122)**: the production, `ExprKind::Emit` of the syntax tree and of the object model, their printer, lowering, walk, check, reflection, resolver, typing (`ModuleTyping::emit`), elaboration (`lower_emit`) and `ValueForm::EmitStatement` are deleted. `emit!(` is the macro `E0901` (A.1 rule 4) in an expression, a module body and a file's items, its help "write `emit(…)`" (`ParseDiagnostics::macro_error` takes the macro's name); the parse-time `E0601` and `E0602` went with the production (the spec's `E0602` is an elaboration code since T121, so its three parse fixtures left `msl/errors.rs`, and `every_parse_phase_row_has_a_fixture` counts 17). T118's twin `records/emit_bang.msl` is deleted and `emit_writes_the_records_it_wrote_before` states the records of `emit_call.msl` itself; the generated comment `// emit! to stream` reads `// emit to stream` (no golden holds it). `docs/pom/{model,mapping,reflection}.md` lose the node; B.1 construct 52 and 53 name `finish` and `check`.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(msl): the emit form is gone from the grammar`

---

### T123: `include_str` is a function; no `!` form remains

**What**: `pub const extern "intrinsic" fn include_str(path: str) -> str;` beside `parse_table`; the production and its 6 `.msl`, 21 Rust-test, 27 spec and 11 Book uses follow; A.1 rules 4 and 5 become design.md's one rule; Appendix B loses the `!` forms row and constructs 44 and 45 (S3).
**Where**: `crates/piperine-lang/std/io.msl`
**Depends on**: T122
**Reuses**: T118
**Requirement**: CC-11 (AC 1, AC 3)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] `a_bang_form_is_a_parse_error` passes whole and `include_str_is_a_std_function` passes under `**Run stddecl**`
- [x] The lexer has no token and the grammar no production for a `!` form; the revision note names S3
  > The first half holds (`a_bang_form_is_a_parse_error`). Unticked by phase 17 verification (P17-7) for the second, re-ticked by T114: `the_revision_note_names_every_special_case_removed` now exists and passes for S3.
- [x] Gate check passes: Golden, and `cargo test -p piperine --test book`

**Departures (T123)**: `include_str` is `LanguageItem::IncludeStr` (`io::include_str`), typed by `ExpressionTyping::include_str` (a call outside a `const` initializer is `E0610`, a path that is no literal `E0611`, now an elaboration code) and read through `Design::included_path` by the const evaluator, the file reader and the text resolver; `ExprKind::IncludeStr` (syntax tree and object model), its production, printer, lowering, `ValueForm::IncludeStr` and the parse-time `E0611` fixture are deleted, and `include_str!(` is the macro `E0901` with the help naming the function. Appendix A.1 rules 4 and 5 are one rule (the later rules move up one: the references to 6 and 8 follow); Appendix B loses construct 44 `emit` and 45 `include_str` (the `emit` kept in T121), the `!` forms row and the `calls` count, so it counts 58 (B.3.5 amendments 1 to 9); `b1_counts_58_constructs` (renamed in phase 17's fix round, it kept its old name here) asserts 58. `docs/pom/{model,mapping}.md` lose the node and renumber. The Book's engine part counts nine items, its `std::io` table names `include_str`, the 11 uses and four rows follow, and `types~e23ea6a6` replaces the claim of the `!` forms (its test is `no_built_in_bang_form_exists`). `std/io.msl` declares it beside `parse_table`; the engine table counts nine.

**Tests**: integration
**Gate**: golden

**Commit**: `feat(std): include_str is a function and no bang form remains`

---

### Phase 18 tasks: B9 Names: glossary, one module layout, the IR

### T124: The glossary and the rename map

**What**: Review `data/glossary.tsv` (findings.md §1.3 (a); Q2) and write `data/dictionary.txt`; write `.specs/features/code-clarity/renames.tsv` with every declared name of §1.3 (b) and its new name (re-taken by the scan on this commit), the bare type names of §1.3 with their subject, and the module names of §1.3 (c).
**Where**: `.specs/features/code-clarity/renames.tsv`
**Depends on**: T85, T114, T123
**Reuses**: findings.md §1.3
**Requirement**: CC-05
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] Every row of the naming allowances has a row in `renames.tsv` or a glossary term; no new name collides in its scope (a unit test of `Glossary` over the map)
- [x] Gate check passes: Quick

**Departures (T124)**: The glossary and `dictionary.txt` already existed (T7); this task reviewed them against the scan and grew them: 101 glossary rows (the numeric types `f16..f128`/`i8..i128`/`u8..u128`, the circuits `rc`/`rl`/`rlc`, `db`, `vt`, the converters `pwm`/`adc`/`dac`/`pfd`/`sar`/`dff`/`tgate`/`tribuf`, the SPICE and Verilog-A spellings `pnjlim`/`limexp`/`chgtol`/`tnom`/`dtemp`/`absdelta`, the tool and standard-stream words `serde`/`faer`/`miette`/`toml`/`stdout`/`stderr`, the Rust words `pub`/`ref`/`impls`/`cfg`, the buck slice's `pgood`/`vin`/`vout`/`setpoint`, ...) and 132 dictionary words (plain words the dictionary lacked: `affine`, `undriven`, `untaken`, `radix`, `taking`, `uniqueness`, and the full words the renames produce: `declaration`, `stimulus`, `capacitance`, `milliseconds`, ...). Q2 holds: `eval`, `spec`/`specs` and `param` are glossary terms and have no row. One guard change: a numeric type spelling (`f64`, `u8`, `i128` at the start of a word) is one part of its own kind in `NameWords`, as a diagnostic code is, because the splitter dropped the digits and left a bare `f`, `u` or `i`; 5 cases pin it. That change and the new words took the naming allowance from 2 014 to 1 360 findings; the rows that closed were deleted, none raised. `renames.tsv` (7 columns: old, new, kind, crate, file, scope, task) holds 1 672 rows: every remaining `undeclared_words` row (1 360 findings, 1 244 distinct `file::name` keys) and every `repeated_type_names` row (300) of a type or trait (the variants that share a key with a type are covered by the type's row). The `task` column names the task that executes it (T126 ir, T127 `msl/`, T128 `pom/`, T129 `types/`, T130 `elab/` and the other front-end directories, T131 a language type that needs only its subject, T132 abi, T133 the sub-solvers, T134 solver, T135 plan/project/numbers, T136 the rest, T137 modules). A bare type name keeps the bare name only when it is the single holder of it (a word rename that takes an unused name, or the one existing holder); every other member takes its subject (`SyntaxExpression`, `BodyExpression`, `ReflectedExpression`, `DependencyWalk`, `UnrollHeld`, ...), so the final names are unique across the workspace and no rename takes a name that another file's type or trait holds today (the first pass claimed this without checking it; fix round 1 adds `RenameMap::collisions_with_declared`, run by `the_rename_map_is_complete_and_collision_free`, and re-named the seven rows that clashed with a type of another file: `Recv` to `MemberReceiver`, `V` to `StandardValue`, `TolComparator` to `ToleranceWatchComparator`, `EnvProbe` to `EnvironmentProbeDevice`, `Fns` to `LimitFunctions`, `Isource` and `Vsource` to `CurrentSourceDesign` and `VoltageSourceDesign`). The one cross-crate dependency: the IR's `Statement` takes the bare name, so abi's `Statement` becomes `ShapeStatement` in T126. Test-only types may repeat across files, so the map checks them per file. The module rows (39) include the M2 names of §1.3 (c): `core` to `circuit`, parser `base`/`entry` to `tokens`/`parse`, `sens` to `finite_difference_sensitivity`, ir `handle`/`written` to `reading`/`written_locals`, test support `alone`/`both`/`mixed`. `the_rename_map_is_complete_and_collision_free` (`tests/naming.rs`) holds the three claims: every new name is made of words and glossary terms, no two rows give one name to one place (a type or trait: the workspace), and every row of the two naming allowances has a row in the map. Two glossary rows name a name that the map renames (`rev`'s `diode_rev`): the task that renames it deletes the glossary entry (the guard says so).

**Note (fix round 1, from verification P18-3, P18-5, P18-7, P18-8)**: the naming scan did not see the named fields of an enum variant (`Expression::Math { f, args }`, `Stimulus { mag }`), so the allowance and the map missed them. `ScanVisitor::visit_item_enum` now records each named variant field as a field scoped `Enum::Variant`. This is the one allowed growth of an allowance in this phase, and it is a measurement fix, not a new tolerance: the findings it exposed, and the ones from the glossary rows demoted below, were measured once and entered at their measured count (`undeclared_words` 1 215 findings in 1 109 keys became 1 362 in 1 168); the IR's own were renamed on the spot, so no row of `piperine-ir` or `piperine-ir-fixtures` is among them, and every other finding has a `renames.tsv` row (169 rows added, 1 670 became 1 839; each row owned by the task of its crate). The executed IR renames: variant fields `args` to `arguments`, `f` to `function` (`Math`) and `limiter` (`Limit`), `x` to `unlimited` (`Limit`) and `abscissa` (`Table`, `TableSlope`), `mag` to `magnitude`, `cond` to `condition`, `op` to `operator`, `lhs`/`rhs` to `left`/`right`, `a`/`b` to `first`/`second` (`Same`), `e` to `expression` (`Cross`); the serde keys follow and the hand-written JSON of two IR tests follows them. Glossary: the rows that legitimised a Rust-only abbreviation with a cheap full word are gone (`kmax`, `osc`, `integ`, `rng`, `pod`, `err`, `rhs`, `lhs`), their uses have rows (task of the crate), and three tests whose names used them are renamed (`repoints/T126.tsv`); `sim` stays, redefined as the reserved `sim` stream of MSL text, and `io` stays, being the `std::io` namespace; five dictionary words were added (`inclusive`, `iterable`, `reversible`, `scrutinee`, `looked`). The map keeps its rows of executed renames with their file as it is today (the IR's `deps` rows now name `src/dependencies/`).

**Tests**: integration
**Gate**: quick

**Commit**: `docs(specs): the glossary and the rename map`

---

### T125: One module layout

**What**: Every `x/mod.rs` becomes `x.rs` beside `x/` (Q6); the hygiene test `mod_rs_declares_only` is replaced by `no_file_is_named_mod_rs`.
**Where**: `crates/piperine-repository-guards/tests/structure.rs`
**Depends on**: T124
**Reuses**: findings.md §1.10 M3
**Requirement**: CC-02
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `no_file_is_named_mod_rs` passes under `**Run structure**`; no `use` path changes
- [x] Gate check passes: Quick for every crate that had a `mod.rs`

**Departures (T125)**: 28 `x/mod.rs` moved to `x.rs` beside `x/` (`git mv`, so history follows): analog-solver 2 (`device`, `math`), lang 22 (`elab` and its `analog`, `consts`, `digital`, `functions`, `structure`, `structure/reach`, `value`; `msl` and `msl/parser`; `pom`, `pom/lower`, `pom/reflect`, `pom/resolve`; `types` and its `analog`, `carrier`, `generics`, `module`, `pattern`, `traits`, `value`), parity 1 (`scenario`), solver 3 (`analyses`, `core`, `protocol`). Not one `use` path, `mod` line or `#[path]` changed (rustc resolves both layouts to the same module). The findings counted 14 `mod.rs`: the tree had 28 by now. What followed: the three `undeclared_words` allowances that keyed a row by a `mod.rs` path (lang 20, solver 1, analog-solver 1) and the `file` column of `renames.tsv` were re-keyed (net zero, re-sorted); the analog-solver module list of `crate_boundaries.rs` names `math.rs`. `mod_rs_declares_only` (a 60-line ceiling on a file that no longer exists), its `ModRsFiles` helper, its three allowance rows and the three rows `renames.tsv` held for those helpers (1 672 rows became 1 669) are deleted; `no_file_is_named_mod_rs` (`tests/structure.rs`, over `StructureRules::mod_rs_files`, with a unit test of the rule) replaces it, and the ledger row that listed it as a dangling proof of C2 is deleted. `repoints/T125.tsv` records the replacement; no active feature cited the removed test in a proof line, so `repoint` rewrote nothing. `rs` is a glossary term now (`mod_rs`), with the three SPICE-diode names (`diode_rs…`) as its other-meaning names; T136 renames them and deletes that third column. The guard's module-file resolution still reads `mod.rs` and `x.rs` alike (it models rustc, not the layout). No doc cites a `mod.rs` path (`docs/spec`, `CLAUDE.md` and the architecture notes name directories), so none changed.

**Tests**: integration
**Gate**: quick

**Commit**: `refactor: one module layout, no file named mod.rs`

---

### T126: The IR's names

**What**: Rename the declared names of `piperine-ir` by `renames.tsv` (`Expr` → `Expression`, `Stmt` → `Statement`, …) and every use in the workspace.
**Where**: `crates/piperine-ir/src`
**Depends on**: T125
**Reuses**: T124
**Requirement**: CC-05
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `piperine-ir` has no row in the naming allowance; the printed IR text is unchanged (its keywords are not Rust names)
- [x] Gate check passes: Golden

**Departures (T126)**: 178 rows of `renames.tsv` were executed: the 162 of `piperine-ir` (45 types, 51 methods, 38 fields, 23 variants, 4 test functions, and the module `deps`), 15 of `piperine-ir-fixtures` and abi's `Statement`. Method (no rust-analyzer): a token-level rename (comments only inside backticks, a string only for `{name}` inline arguments, never a macro or `std::env`) over `piperine-ir` for every abbreviated name that has one new spelling, then a compile-driven loop (`cargo check --message-format=json`, the primary span of each unresolved-name error replaced, a struct shorthand kept as `new: old`) over the whole workspace until it built, then the word-named types by hand. Three rows are not the task's own: the module `deps` becomes `dependencies` here, not in T137, because its allowance row has to go with the crate's (`src/deps.rs` and `src/deps/` moved with `git mv`); the IR's `Statement` takes the bare name, so abi's `Statement` becomes `ShapeStatement` here (the transpiler's generated `use piperine_abi::raw::{.., ShapeStatement, ..}` and its printed struct follow, and so does the text of every compiled design: the cache hash changes); and 15 methods and fields of `piperine-ir-fixtures` that the IR's tests call under the same words as the IR's own (`stmt`, `env`, `ex`, `stim`, `int`, `un`, `col`, ...) are renamed with them (their `task` in the map is T126). Names that carry a subject are the bare types of the map: `Step` is `ContributionStep` and `StatementStep`, `Scope` is `WalkScope` and `PrintScope`, `Printer` is `IrPrinter`, the id types are `IrNetId` and `IrTypeId`, and `Expr`, `ExprId`, `Stmt`, `StmtId` are `Expression`, `ExpressionId`, `Statement`, `StatementId`. The IR's printed text is unchanged (`tests/text` goldens pass with no golden edited); one diagnostic would have changed (the four comparisons' variants are `LessThan` and so on, and the checker's messages printed their `Debug`), so `BinaryOp::diagnostic_name` (fix round 1: now the variant's full name, the spelling the transpiler prints) says `LessThan`, `LessEqual`, `GreaterThan` and `GreaterEqual` in the checker's messages. The IR's serde field and variant names follow the Rust names (nothing pins that JSON but the hand-edited IRs of `tests/model/check.rs` and `tests/text/print.rs`, whose keys, written as strings, follow: `exprs`, `stmts`, `ty`, `Stim`, ...); `a_finished_ir_has_no_mutating_operation` (fix round 1) guards every `impl` of the handle module whatever its type is called (and the `impl`s of `Ir` elsewhere), so a later rename cannot silence it; the handle types are `NatureHandle`, `FunctionHandle`, `InstanceHandle` and `NetHandle` (subject first, so T137's `reading` module does not stale them); one lang assertion read the `Debug` of an IR integer (`Int(1)`, now `Integer(1)`). Four tests were renamed (`repoints/T126.tsv`: `derives_imply_what_derivable_says`, `the_core_prints_are_unchanged`, `limit_and_stimulus_sites_are_indexed`, `the_node_table_names_nature_declarer_and_initial_value`); the first was cited by two closed features' `proofs.md`, which a rename does not rewrite, and this paragraph cites it, and `UnnamedTests::named_words` reads every `tasks*.md`, so it needs no row of `uncited_tests.tsv` (the first pass added one; fix round 1 deleted it). Allowances only fell: `undeclared_words` 1 360 to 1 215 findings (1 244 to 1 109 keys), `repeated_type_names` 300 to 237 rows (the 40 of the IR, and 23 of other crates whose twin in the IR was the only repeat: abi `FunctionSpec`, digital `NetId` and `NetSpec`, ...; their rename rows stay in the map and are now optional), and the 50 rows of `undocumented_items`, `impls_away_from_their_type` and `crate_docs`, two worklists and the ledger that keyed an IR name or the `deps` path were re-keyed net-zero. No doc names an IR item. Gates: build 0 warnings; guards 129; `piperine-ir` and `piperine-transpile` 331; `piperine-cli` `twins` and `book` 24; `piperine --test book` 358; `piperine-parity` 658; lang, plan, interp and api 1 933.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(ir): spell out the abbreviated names`

---

### Phase 19 tasks: B9 Names, front end

### T127: The names of `msl/`

**What**: Rename by `renames.tsv` the declared names of `piperine-lang/src/msl` (`Kw` → `Keyword`, `Punct` → `Punctuation`, `Lit` → `Literal`, `Pat` → `Pattern`, `Attr` → `Attribute`, `Dir` → `Direction`, `ident` → `identifier`, …) and every use.
**Where**: `crates/piperine-lang/src/msl`
**Depends on**: T126
**Reuses**: T124
**Requirement**: CC-05
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `msl/` has no row in the naming allowance
- [x] Gate check passes: Quick, and `cargo test -p piperine-api -p piperine-cli`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(msl): spell out the abbreviated names`

**Departures (T127)**: Method: declaration sites renamed from the rows' file and scope (a brace-matching pass, no token rename of bodies), then a compile-driven loop over `cargo check --workspace --all-targets` that renames each unresolved name at its error span (a struct shorthand kept as `new: old`); a name with several new spellings was chosen by the module path of the `use` prefix, a glob import or a qualifier. 180 rows of `msl/`; a variant glob-imported by `use Enum::*` (`Gt`, `Lt`, `Priv`, ...) became a silent binding and was renamed by hand in `lexer.rs`, `print.rs` and `parser/{diagnostics,entry}.rs` (the formatter tests caught it); the serde `from = "LiteralKindRepr"` string follows; `Dir` is now `Direction` in `docs/pom`. The Rust names of the POM docs that belong to `pom/` follow in T128.

---

### T128: The names of `pom/`

**What**: The same for `pom/` (`Decl…` → `Declaration…`, `res` → `resolution`, `krate` → `crate_name`, …); `docs/pom/` follows.
**Where**: `crates/piperine-lang/src/pom`
**Depends on**: T127
**Reuses**: T124
**Requirement**: CC-05
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `pom/` has no row in the naming allowance; `docs/pom/` names existing items
- [x] Gate check passes: Quick, and `cargo test -p piperine-api -p piperine-cli`

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(pom): spell out the abbreviated names`

**Departures (T128)**: Method: declaration sites renamed from the rows' file and scope (a brace-matching pass, no token rename of bodies), then a compile-driven loop over `cargo check --workspace --all-targets` that renames each unresolved name at its error span (a struct shorthand kept as `new: old`); a name with several new spellings was chosen by the module path of the `use` prefix, a glob import or a qualifier. 298 rows of `pom/`; the POM's serde keys follow the Rust names (`crate_name`, `expressions`, `statements`, `declarations`, `expression_parent`, `resolution`, the `Declaration` variant), and the tests that hand-edit the design JSON (`tests/pom/{corpus,body,crates,reflect}.rs`) follow; `docs/pom` headings, signatures, field and variant-field tables and fences follow (`every_public_pom_type_has_a_heading`, `every_reflection_method_is_documented`, the fence doctests are green).

---

### T129: The names of `types/`

**What**: The same for `types/` (`Ty` → `CheckedType`, `Res` → `ResultType`, `Recv` → `Receiver`, `CoreSig` gone with T114, …).
**Where**: `crates/piperine-lang/src/types`
**Depends on**: T128
**Reuses**: T124
**Requirement**: CC-05
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `types/` has no row in the naming allowance
- [x] Gate check passes: Quick

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(types): spell out the abbreviated names`

**Departures (T129)**: Method: declaration sites renamed from the rows' file and scope (a brace-matching pass, no token rename of bodies), then a compile-driven loop over `cargo check --workspace --all-targets` that renames each unresolved name at its error span (a struct shorthand kept as `new: old`); a name with several new spellings was chosen by the module path of the `use` prefix, a glob import or a qualifier. 33 rows of `types/`; the row `IntAbs` of `callee.rs` names a variant that file does not declare (it is the IR's, renamed in T126), so it closes with nothing to do.

---

### T130: The names of `elab/`

**What**: The same for `elab/` (`Env` → `Environment`, `Deps` → `Dependencies`, `init` → `initial`, …).
**Where**: `crates/piperine-lang/src/elab`
**Depends on**: T129
**Reuses**: T124
**Requirement**: CC-05
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `elab/` has no row in the naming allowance
- [x] Gate check passes: Golden

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(elab): spell out the abbreviated names`

**Departures (T130)**: 196 rows of `elab/`. The goldens, twins and Book outputs are unchanged. Outside `elab/`, `crates/piperine-api/src/source.rs` changed at three call sites, and `crates/piperine-api/src/project.rs`, `crates/piperine-api/src/session.rs`, `crates/piperine-parity/src/bench.rs` and `crates/piperine-parity/tests/parity/op.rs` changed too. the 75 test functions of the map's `function` rows were renamed with `repoints/T130.tsv`; thirteen of them were cited only by closed features' `proofs*.md` under their old names, which a rename does not rewrite, so this paragraph cites the new names (`UnnamedTests::named_words` reads every `tasks*.md`): a_site_under_an_if_is_refused_not_incorrectly_lowered, frequency_analysis_and_bound_step_lower, the_standard_library_digital_to_analog_gives_transition_the_level_of_its_input, division_by_zero_is_infinity_not_an_error, numeric_rows_lower_to_methods_and_checked_operations_to_pairs, the_standard_library_polynomial_helpers_fold, inherited_lexical_forms_tokenize, functions_constants_metas_and_generics_round_trip, construct_counts_58_constructs, frequency_analysis_kinds_and_bound_step_type, multiplicity_and_dtemp_bound_in_a_param_block_are_e0320_like_any_unknown_param, instance_name_types_as_the_pub_item, the_array_iterator_and_range_rows_type_check.

---

### T131: A bare type name takes its subject, front end

**What**: Each type name `piperine-lang` declares more than once or shares with another crate (`Step`, `Walk`, `Scope`, `Ctx`, `Frame`, `Site`, `Shape`, `Value`, `Key`, `Row`, …) takes its subject by `renames.tsv`.
**Where**: `crates/piperine-lang/src`
**Depends on**: T130
**Reuses**: T124
**Requirement**: CC-05 (AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `no_bare_type_name_is_declared_twice` passes with no row for `piperine-lang`
- [x] Gate check passes: Golden

**Tests**: integration
**Gate**: golden

**Commit**: `refactor(lang): each type name says its subject`

**Departures (T131)**: (P19-3 and P19-6 follow-ups: `krate` became `crate_id` for the `CrateId` fields, `crate_named` for `Design`'s lookup by name and `owning_crate` for the handles, not `crate_name`; `BinOp`, `SyntaxUnaryOp`, `Meta`, `MetaDoc`, `MslStep`, `Flow` and `HostSourceParam::V0/V1` took `BinaryOperator`, `SyntaxUnaryOperator`, `PomMetadata`/`SyntaxMetadata`, `PomDoc`, `SyntaxPlaceStep`, `IterationOutcome` and `Potential0/Potential1`; seven test names took names for what they test, `repoints/T130b.tsv`; `docs/pom` was rewritten to the current Rust names and `#### TypeId` is `#### BodyTypeId`.) Method: declaration sites renamed from the rows' file and scope (a brace-matching pass, no token rename of bodies), then a compile-driven loop over `cargo check --workspace --all-targets` that renames each unresolved name at its error span (a struct shorthand kept as `new: old`); a name with several new spellings was chosen by the module path of the `use` prefix, a glob import or a qualifier. 99 rows of `piperine-lang`: the types carry `Syntax`, `Reflected`, `Body`, `Declared`, `Pom` and the like; `docs/pom` follows for the reflection types (headings, `Name<'d>` signatures, mapping-table cells, fences, a variant spelled `Type::Path` stays `Path`). The data file `owners.tsv` row `Printer` is `SyntaxPrinter`; comments that name an old bare type in backticks are left for T140's guard, since a bare word such as `Path` or `Field` also names MSL syntax there.

---

### Phase 20 tasks: B9 Names, back end

### T132: The names of `piperine-abi`

**What**: Rename by `renames.tsv` (`ptr`, `buf`, `idx`, … ; `Eval` and `…Spec` stay, Q2) and every use, the transpiler's printed text included; the goldens move by identifier only.
**Where**: `crates/piperine-abi/src`
**Depends on**: T126
**Reuses**: T124
**Requirement**: CC-05, CC-09
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the naming allowance
- [x] `git diff --word-diff` of `crates/piperine-transpile/tests/golden/` shows renamed identifiers and nothing else (pasted in the commit body)
- [x] Gate check passes: Golden

**Departures (T132)**: the 43 rows of `renames.tsv` owned by T132 were executed (24 types, 1 trait, 11 fields, 5 methods, 1 variant, 1 test function) with rust-analyzer's rename over the whole workspace (a script finds each declaration from its row and asks the server for the rename, so uses, imports, struct shorthands and inline format arguments follow). The embedded names of generated code were then spelled by hand in `piperine-transpile/src/print` (`DeviceEval`, `DeviceReact`, `DeviceValues`, `DeviceFlow`, `CallModule`, `RawShape`, `ShapeCell`, `ShapeField`, `ShapeLayout`, `ShapeBuffer`, `ShapeFunctionSpec`, `cx_.jacobian()`, the `initial_value:` pin field, and the `RESERVED` list of names an MSL name must not shadow); the five goldens moved by identifier only (`git diff 5b8b727b2 abf587233 --word-diff=porcelain` of `tests/golden/`, by token count, shows only renamed spellings: `Cell`→`ShapeCell` 58, `Eval<'_>`→`DeviceEval<'_>` 18, `FunctionSpec`→`ShapeFunctionSpec` 26 (`s.function(` and `..::default()`), `init:`→`initial_value:` 7, `cx_.jac()[n]`→`cx_.jacobian()[n]` 13, and per file 5 each `ShapeBuf`→`ShapeBuffer`, `Shape`→`RawShape`, `Module`→`CallModule`, `Flow`→`DeviceFlow`, `React`→`DeviceReact`, `Values`→`DeviceValues`, plus the reordered `use` lists; no other token changes; the spellings, `Cell`, `Eval<'_>`, `FunctionSpec`, `ShapeBuf`, `Module`, `Flow`, `jac`, ... to the new ones). The names `thunk::module` and `thunk::library` stay (not rows of T132; findings.md 1.2). The Book's Rust device listing and its four abi block fingerprints (`tests/book/inventory.tsv`), and the one source assertion of `tests/book/compiler.rs`, follow. One test was renamed (`repoints/T132.tsv`). Allowances only fell: the 15 `undeclared_words` and 20 `repeated_type_names` rows of piperine-abi are gone, with 8 `repeated_type_names` rows of other crates whose abi twin was the only repeat; the abi-keyed rows of `undocumented_items`, `impls_away_from_their_type` and `test_only_items` were re-keyed net-zero.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(abi): spell out the abbreviated names`

---

### T133: The names of the two sub-solvers

**What**: The same for `piperine-analog-solver` and `piperine-digital-solver` (`dt`, `h` → `time_step`, `jac` → `jacobian`, `coeffs`, `tol`, one-letter fields → the quantity's name).
**Where**: `crates/piperine-analog-solver/src`
**Depends on**: T132
**Reuses**: T124
**Requirement**: CC-05
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] Both crates have no row in the naming allowance
- [x] Gate check passes: Quick, and `cargo test -p piperine-solver`

**Departures (T133)**: the 122 rows owned by T133 (41 types, 1 trait, 43 fields, 25 methods, 10 test functions, 2 variants) were executed with rust-analyzer\'s rename over the workspace, as in T132; three method rows (`set_src_scale`, `propose_dt`, `reject_dt` on `ScriptedDriver` and `StepperStrategy`) were closed by the renames of the trait\'s other implementors, and two fields of enum variants (`DagStep::Relax.fns`, `NetWriter::Function.k`) were renamed by a scope that names the variant. Two rows of the map changed: the two test types `Env` of `piperine-digital-solver/tests/engine/{functions,reactions}.rs` were both mapped to `DeviceEnvironment`, which `collisions_with_declared` refuses once both are executed, so they are `FunctionEnvironment` and `ReactionEnvironment`. Five tests were renamed (`repoints/T133.tsv`) and seven renamed tests (five unit tests of `math/integration.rs`, two of `assembly`) that closed features\' proofs cited are unnamed now: `uncited_tests.tsv` holds seven new verdict rows. Allowances only fell (the sub-solvers\' `undeclared_words` and `repeated_type_names` rows are gone, with the rows of other crates whose twin was the only repeat; abi-style re-keys of `undocumented_items` and worklists net-zero).

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(analog-solver): spell out the abbreviated names`

---

### T134: The names of `piperine-solver`

**What**: The same for `piperine-solver`: `dt_min`, `prev_h` and their kin, the two `AnalysisKind`s of the crate take their subject, `Step`, `Source`, `Held`, `Outcome`, `Bound` take theirs.
**Where**: `crates/piperine-solver/src`
**Depends on**: T133
**Reuses**: T124
**Requirement**: CC-05
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the naming allowance or in `no_bare_type_name_is_declared_twice`
- [x] Gate check passes: Quick, and `cargo test -p piperine-api`

**Departures (T134)**: the 133 rows owned by T134 were executed with rust-analyzer's rename over the workspace, as in T132 (six struct shorthands of `SpPort` in `sp.rs` tests needed `reference_impedance: z0` by hand). Seventeen tests were renamed (`repoints/T134.tsv`): their rows of `uncited_tests.tsv` were re-keyed with their verdicts, or, where the closed features cited the old name, given a new verdict row. Allowances only fell: the crate's `undeclared_words` and `repeated_type_names` rows are gone, other allowance rows and worklists keyed by a renamed item were re-keyed net-zero.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: quick

**Commit**: `refactor(solver): spell out the abbreviated names`

---

### T135: The names of plan, project and numbers

**What**: The same for `piperine-plan` (`Stim` → `Stimulus`, …), `piperine-project` (`dir` → `directory`) and `piperine-numbers`.
**Where**: `crates/piperine-plan/src`
**Depends on**: T134
**Reuses**: T124
**Requirement**: CC-05
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The three crates have no row in the naming allowance
- [x] Gate check passes: Golden

**Departures (T135)**: the 50 rows owned by T135 were executed with rust-analyzer's rename over the workspace, as in T132. The embedded runtime of generated code spells two numbers types (`rt.rs`, `rt/widths.rs`, `print/expression/widths.rs`): `rt::WideUInt` and `rt::WideInt` are `rt::WideUnsignedInteger` and `rt::WideInteger` in the printed text, by hand; no golden holds them. Five tests were renamed (`repoints/T135.tsv`) and their `uncited_tests.tsv` rows follow. Allowances only fell.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(plan): spell out the abbreviated names`

---

### T136: The names of transpile, interp, api, cli, parity and the support crates

**What**: The same for the remaining crates. A renamed public item of `piperine-api` is followed by the Book, `examples/` and the tests in this commit (CC-09 AC 2).
**Where**: `crates/piperine-api/src`
**Depends on**: T135
**Reuses**: T124
**Requirement**: CC-05, CC-09 (AC 2)
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] No crate but `piperine-lang` has a row in the naming allowance
  - Note: the rows left outside `piperine-lang` are the module rows of T137 (`config`, `iv`, `num`, `sens`, `rt`, `int`), and the nineteen embedded-runtime rows of `src/rt/*.rs` (the twelve named in T136's Departures and seven more, among them `Extrapolation` and the four `to_int`/`to_uint` rows), which moved to T137 (coordinator decision, logged for T155: goldens may move there, by identifier). The nine twin-named tests are named exceptions, not renames: they mirror the ngspice netlist names of the frozen twins, so the glossary holds them as compound terms (`diode_iv`, `delay_tline`, `tran_dq`, `sens_divider`, `temp_res`, `tnom_res`, `isrc_r`), never as plain words (a plain `iv`, `sens` or `res` would clear every unrelated use: fix round 1 of the verification of this phase), `diode_rs` and `diode_rev` are glossary terms of their own too (no longer third-column entries of `rs` and `rev`), and the twin rows are gone from the map and the allowance; the module rows `iv` and `sens` and the lang `res` (resolution) rows stay.
- [x] `every_row_names_an_existing_test` passes under `**Run book**`; `cargo test -p piperine --test book` passes
- [x] Gate check passes: Golden

**Departures (T136)**: the rows owned by T136 were executed with rust-analyzer's rename over the workspace, as in T132, with two groups settled by the coordinator (see the Note under the first box) (their rows stay in `renames.tsv` and their allowance rows stay): (1) the nineteen rows of the embedded runtime that generated code spells (`src/rt/{real,int,pin,control,commits,table}.rs`: `Real`, `Dual` and its `v`/`d`, `Int`, `UInt`, `Field`, `Tag`, `Depth`, `Index`, `Entry`, `xs`, `ys`, ...): the goldens spell them, and design.md "What may move" lets the runtime's names move goldens only in T132 and T137, so T136 stops short of them (the executed rename was reverted, `rt/*.rs` and the call sites in `piperine-lang/tests/elab_values/values.rs` and the transpile tests are as at the base; the unit test of `rt/real.rs` names the interpreter's renamed `InterpreterDual`); T137, which moves the `rt` path and may move goldens by identifier, can take them. (2) The nine tests of `tests/scenarios.rs` and of `piperine-parity/tests/parity/` named after their twin (`diode_rev`, `diode_rs`, `diode_iv`, `isrc_r`, `delay_tline`, `sens_divider`, `temp_res`, `tnom_res`, `tran_dq`): `every_twin_has_a_scenario_test` and the Book's `every_circuit_of_the_comparison_table_has_a_twin_and_a_scenario_test` look for `fn <twin>() {`, and the twins are frozen, so the tests keep their names (the glossary holds `diode_rs` and `diode_rev` as compound terms like the other seven twin names, and their map and allowance rows are gone; the two other SPICE diode names of the `rs` row were renamed and left). (3) Nothing else. By hand: `SpPort`/`Panel` struct shorthands rust-analyzer left unresolved, `P._x` is `_unused_abscissa` (the underscore keeps the field unread without a lint), the five rows whose scope named a variant or type renamed earlier in the run (`Analysis::Sens`, ...) were run with the new scope. Map rows changed: the test types that two or three files each declared under one new name, which `collisions_with_declared` refuses once every file is executed, take a file subject (`WalkLaboratory`, `StimulusLaboratory`, `TermsLaboratory`, `GenericRectangle`, `TermsRandomNumberGenerator`). 150 tests were renamed (`repoints/T136.tsv`; proofs of closed features that cite a renamed unit test were rewritten in place, `parity_oracles.tsv` and `duplicate_tests.tsv` re-keyed). `CLAUDE.md` names `ApiProject` and `ApiVerdict`. No Book listing, example or twin names a renamed api item. Allowances only fell.

**Tests**: integration (the existing targets of the touched crates, unedited)
**Gate**: golden

**Commit**: `refactor(api): spell out the abbreviated names`

---

### Phase 21 tasks: B9 Modules and crates

### T137: Module names say what they hold

**What**: Rename by `renames.tsv`: `elab` → `elaboration`, `rt` → `runtime`, `piperine-solver/src/core` → `circuit`, `deps` → `dependencies`, `diag` → `diagnostic`, `ty` → `checked_type`, `pat` → `pattern`, `iv` → `initial_value`, `num` → `number`, `sens.rs` → `finite_difference_sensitivity.rs`, parser `base.rs` → `tokens.rs`, `entry.rs` → `parse.rs`, `ir/src/{handle,written}.rs` by content (M2). The generated code's `rt::` path follows; goldens move by identifier only.
**Where**: `crates`
**Depends on**: T131, T136
**Reuses**: T124
**Requirement**: CC-02, CC-05
**Lane**: single
**Executor**: Sonnet

**Note (from T136)**: T137 also executes the nineteen embedded-runtime rows (the twelve listed, `Extrapolation` and the `to_int`/`to_uint` rows among the others) that T136 handed over (`piperine-transpile/src/rt/*.rs`: `Real`, `Dual` and its `v`/`d`, `Int`, `UInt`, `Field`, `Tag`, `Depth`, `Index`, `Entry`, `xs`, `ys`, `concat`), together with the `rt` path move; the goldens move by identifier only there.

**Done when**:

- [x] `no_module_is_named_for_no_concern` passes under `**Run structure**` with no allowance row
- [x] The golden word-diff holds identifiers only (pasted in the commit body); `CLAUDE.md`'s paths follow
- [x] Gate check passes: Golden, and `cargo test -p piperine-api -p piperine-cli`

**Departures (T137)**: the 49 rows of `renames.tsv` owned by T137 were executed: 30 modules (the task's list, and the test and fixture modules `mixed`, `alone`, `both`, `entry` and `consts`) and the 19 rows of the embedded runtime that T136 handed over (10 types, 5 methods, 4 fields). Method: rust-analyzer's rename over the workspace, driven by a script that finds each `mod x;` (or declaration) from its row and applies the server's edit (a module rename moves its file and its directory with `git mv`, so history follows), as in T132; the runtime rows were renamed the same way from their declaration. What the server does not follow was done by hand: 45 `crate::elab::` and `pub(in crate::elab)` paths in `elaboration/constants/evaluator/*` and the lang tests; the text of `runtime.rs` (the `include_str!` paths, the file names `runtime.rs`, `runtime/integer.rs`, ..., and the `ROOT` text with its `pub mod integer;` and re-exports); the generated code's spelling in `print/` (`runtime::`, `RuntimeReal`, `RealDual`, `.value` and `.derivatives` of a dual, `UnsignedInteger`, `Integer`, `ControlIndex`, `ControlDepth`, `PinField`, `PinTag`, `.to_integer`, `.to_unsigned_integer`, `LevelWords::concatenate`), `RESERVED` in `print/text.rs` (`runtime`, `RuntimeReal`, `RealDual` in place of `rt`, `Real`, `Dual`) and its test rows, the cache file `runtime.rs`, and the test probes' own root texts (`tests/print/probe.rs`, `number_widths.rs`). The goldens (`tests/golden/*.rs`) moved by identifier only: `rt` to `runtime`, `Real` to `RuntimeReal`, `Dual` to `RealDual`, `.v` to `.value`, `.d` to `.derivatives` (the word-diff is in the commit body); the text of every compiled design changes, so every cache key changes with it. Two tests follow the reserved name: `Names::runtime` of `tests/analog/differential.rs` names its module `Runtime` (it exercised a module whose printed name equals the reserved module name, `rt_`, now `runtime_`), and `tests/book/compiler.rs` asserts `R: RuntimeReal` and `RealDual::<2>`; the Book listing of the resistor's analog block (`compiler#3`) says `R: RuntimeReal` and its inventory fingerprint is re-keyed (no other block changed). Data that keys a path: `worklists/*.tsv`, `renames.tsv`'s `file` column, `uncited_tests.tsv`, `std_items_found_by_spelling.tsv` were re-keyed by the git rename list (153 files); `allowances/*/{undocumented_items,impls_away_from_their_type,crate_docs}.tsv` were re-keyed net-zero (every row that moved, unlisted equals stale), `undeclared_words` rows of the renamed modules were deleted (13 transpile, 10 lang, 3 analog-solver, 1 solver), none raised; the root docs of `piperine-parity`, `piperine-device-fixtures` and `piperine-ir-fixtures` name `mixed_design` and `single_body`. Nine tests of closed features are cited by a `Proof:` line of `tasks.md` and `proofs.md` as `rt::...::tests::...`: the nine lines name `runtime::...` (`runtime::integer::tests` for `int`), as T136 did for the renamed tests; the two `**Run rt**` lines of `composite-values` and `unknown-semantics` filter `runtime::`; the Book inventory's `covered_by` of the 34 `mixed` rows names `book::mixed_design::`. `docs/pom` cites `src/pom/declaration.rs` and `src/pom/standard_library.rs`; `CLAUDE.md` and `GAPS.md` name `elaboration/`, `runtime/` and `circuit/circuit.rs`. The rows stay in `renames.tsv` (the file column follows the move); the module `int` of the runtime is `integer`, so the generated file is `runtime/integer.rs`. Gates: build 0 warnings (the four `--no-run` lines too); guards 134; lang, lang-fixtures, ir, ir-fixtures, analog-solver, digital-solver, solver, device-fixtures, abi, numbers, transpile, api, cli, plan, interp, project, parity 3 823; `piperine --test book` 358 and `--test integrated` 42.

**Tests**: integration
**Gate**: golden

**Commit**: `refactor: module names say what they hold`

---

### T138: `piperine-interp` becomes `piperine-interpreter`

**What**: Rename the crate (directory, every `Cargo.toml`, every `use`), `repoint` with `rename-crate` over every feature and this file, the Book's organization chapter, `CLAUDE.md`, `AGENTS.md`, `README.md`, `GAPS.md`, `ROADMAP.md` (Q3).
**Where**: `crates/piperine-interpreter`
**Depends on**: T137
**Reuses**: T4's `rename-crate`
**Requirement**: CC-05
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `grep -rw piperine-interp` and `piperine_interp` find nothing outside `proofs*.md` and `retired.tsv`
- [x] Gate check passes: Ledger, and `cargo test -p piperine-interpreter -p piperine-cli --test twins`

**Departures (T138)**: the crate moved with `git mv` (`crates/piperine-interp` to `crates/piperine-interpreter`, and its allowance directory), and every `Cargo.toml`, `use`, path, doc and data file of the tree names the new name (a script over `git ls-files`, hyphenated and underscored spellings, whole words only; `Cargo.lock` follows); `repoints/T138.tsv` (`rename-crate`) rewrote the `-p` flags and prefixes of the features' cargo commands and the inventory. The first box is met except in the code-clarity feature's own narrative files (`spec.md`, `design.md`, `findings.md`, `suite-report.md`, `verification.md`, `tasks.md`) and the map `repoints/T138.tsv`: they name the old crate as the subject of the rename (the T138 heading, spec Assumption 15, the measurements of earlier phases and the old paths of tasks already done), and rewriting them would erase what the rename was; 39 lines. The Book's organization chapter (the crate graph) and `CLAUDE.md`, `AGENTS.md`, `README.md`, `GAPS.md`, `ROADMAP.md` name `piperine-interpreter`; no Book block fingerprint moved. Gates: build 0 warnings (four `--no-run` lines too); guards 134 (the proof ledger included); `piperine-interpreter` and `piperine-cli` 216 (`twins` among them); `piperine --test book` 358.

**Tests**: integration
**Gate**: ledger

**Commit**: `refactor: rename the interpreter crate`

---

### T139: `piperine-lang` becomes `piperine-language`

**What**: The same for `piperine-lang` (spec Assumption 15); this file's `**Build**` and `Run` lines follow.
**Where**: `crates/piperine-language`
**Depends on**: T138
**Reuses**: T138
**Requirement**: CC-05
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `grep -rw piperine-lang` and `piperine_lang` find nothing outside `proofs*.md` and `retired.tsv`
- [x] Gate check passes: Ledger, and `cargo test -p piperine-language`

**Departures (T139)**: same method as T138 (`git mv` of the crate and of its allowance directory, a script over `git ls-files` for the hyphenated and underscored spellings with whole-word matching, `repoints/T139.tsv` for the cargo commands; `Cargo.lock` follows). Two departures. (1) `piperine-lang-fixtures` becomes `piperine-language-fixtures` (and `piperine_lang_fixtures` its underscored form), which the task does not list: `grep -w piperine-lang` matches the first word of `piperine-lang-fixtures`, so the first box cannot be met with the fixtures crate left behind, and a crate named by the abbreviation beside one spelled out would be the inconsistency the phase removes. The crate table, `target_plan.tsv`, the dependency graph guard and `KEPT_CRATES` follow. (2) The first box is met except where the old name is the subject: the code-clarity feature's own narrative files (`spec.md`, `design.md`, `findings.md`, `suite-report.md`, `verification.md`, `tasks.md`), `repoints/T139.tsv`, and the compounds `piperine-lang-server` (the deleted crate) and `piperine-lang-level` (two sentences of `declared-language-surface`), which are other names that `-w` also matches; the retired test name `hygiene_guard_lives_in_piperine_lang` is one word. The frozen fixture directory `tests/fixtures/preformat/crates/piperine-lang` moved to `.../piperine-language` (a path mirroring the shipped file's, its files unchanged but for the same text rename as the shipped ones), and the formatter test that walks it passes. Nineteen rows of `allowances/proof_ledger.tsv` (the code-clarity proofs of `refusals`, `stddecl` and `variadics`, dangling until the crate had its name) are deleted: the ledger guard names them. The `> Until T139 renames the crate` note under the Run lines is left as written. Gates: build 0 warnings (four `--no-run` lines too); guards 134; lang, language-fixtures (doctests included), transpile, api, plan, interpreter, cli, project, parity with `piperine --test book` and `--test integrated` 3 363 passed.

**Tests**: integration
**Gate**: ledger

**Commit**: `refactor: rename the language crate`

---

### T140: The naming guard is strict

> **Note (coordinator, from the Phase 19 re-verification 2):** strengthen `every_rust_looking_name_of_the_docs_is_declared` (crates/piperine-lang/tests/pom/docs.rs) before or with the strict guard: (N1) split composite backticked spans (signatures, generics like `Option<ReflectedBinding<'d>>`, struct-like cells) into their identifiers and `A::b` pairs and judge each; (N2) judge a variant list against the enum it follows, so a stale type name spelled like some variant (`Index`, `Path`, `Field`) no longer passes.

**What**: Delete the naming allowances (every crate is empty); add `no_renamed_name_survives_in_a_comment` over `renames.tsv`'s old names in comments, doc comments and diagnostics' prose.
**Where**: `crates/piperine-repository-guards/tests/naming.rs`
**Depends on**: T139
**Reuses**: T7
**Requirement**: CC-05 (AC 1), CC-10 (AC 4)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `every_declared_name_is_words_or_glossary`, `no_bare_type_name_is_declared_twice` and `no_renamed_name_survives_in_a_comment` pass under `**Run naming**` with no allowance
- [x] Gate check passes: Quick


**Departures (T140)**: (1) `every_rust_looking_name_of_the_docs_is_declared` (`crates/piperine-language/tests/pom/docs.rs`) splits a composite backticked span into its camel-case words and `Type::member` paths and judges each (N1), and judges the first cell of each row of a `Variant` table against the enum named by the heading above it (N2); two planted cases pin both. It found stale names, fixed in `docs/pom`: `Reflect::attr` (now `Reflect::attribute`, three rows of `mapping.md`), the `BodyStatementKind` row `ReflectedExpression { expr, .. }` (now `Expression { expression, .. }`) and `&'d TypeKind` (now `BodyTypeKind`); standard-library names, MSL examples and the `FsPath` alias are listed beside `MSL_NAMES` and `OTHER_CRATES`. (2) The 25 empty naming allowance files are deleted and the allowance loop of `the_rename_map_is_complete_and_collision_free` is gone: the two naming guards pass with no allowance. (3) `no_renamed_name_survives_in_a_comment` (`tests/naming.rs`) over the new module `renamed_names.rs` (a file cut into code, comment and literal text, and `RenamedNames`): an old name of `renames.tsv` is retired when no code, no string literal and no `.msl` file spells it any more, and every backticked or bracketed name of a comment, doc comment or literal that is retired is a finding naming the new spellings. A name some code or MSL still spells (`UInt`, `Int`, `Expr`, the twin test names `diode_rev` and `diode_rs`) is not retired, so the twins need no row and `diode_rev`/`diode_rs` have no map or allowance row left. The first run found 11 mentions (`Site`, `TypeKind`, `AnalysisKind`, `NetSpec`, `Entry`, `Project`), fixed in the comments; before it, a comment sweep (script, not guard) renamed 95 retired names in 53 files and repointed 19 broken intra-doc links of renamed items. Limits, written down: a retired name that is also a live name elsewhere is not found (its comments are checked by the reader and the verifier), and about 30 older broken intra-doc links of `piperine-language` (`Elaboration::..`, `Frame`, `Constant`) and `piperine-abi` were not caused by a rename of the map and are not covered. The guards crate's `deny(missing_docs)` and `every_item_is_documented` forced 17 one-line `///` on the new module's items (the only doc comments written in this phase), and the proof-ledger row `code-clarity C17` that waited for the test is deleted. Gates: build 0 warnings (four `--no-run` lines too); guards 138; `piperine-language` and `piperine-transpile` 1 652. **Fix round 1 (P21-1 to P21-5)**: (a) the guard's `live` set is now code, `.msl` texts and raw-string literals only (the form the fixtures write MSL in), so a retired name in a plain string literal is a finding and no longer shields the comments that spell it; the bare-bracket spans were dropped (prose such as a list of printed cells, `writes [T0]`), links are the backticked ones; a unit test pins the literal case. It surfaced about 130 mentions (`ShapeBuf` in an assert message and ten comments, `propose_dt` and `reject_dt` in `step_fold.rs` and 15 comments, `Stmt`, `Eval`, `React`, `Netlist`, `Scope`, fixture type names such as `FlakyG`), all renamed to the current names; the two panic texts name Rust identifiers and changed with them, no user-facing diagnostic changed. The one explicit kept list (`RenamedNames::KEPT_NAMES`, each with its reason): the MSL grammar productions `sigtype`, `signal_decl`, `nature_decl`, `module_decl`, `fn_decl`, and the Book block tag `diag`, which the grammar tables of `msl/ast.rs` and the parser spell as Appendix B does. Limits stand: a retired name that is also live in code or MSL is not found. (b) `msl/parser/checked_type.rs`, which holds the grammar of types, is `type_syntax.rs` (departure from the design's single target `checked_type` for both `ty` modules; the `renames.tsv` row says `type_syntax`; `types/checked_type.rs` keeps the name, it holds `CheckedType`). (c) the two naming guards call `Findings::assert_none` and never read an allowance file; `RenameMap::allowance_keys` and `RenameRow::allowance_key` are deleted. (d) `CoreNet` and `CoreNetKind` are `CircuitNet` and `CircuitNetKind`, the inner module `circuit::circuit` is `circuit::instance`, and the `//!` of `circuit.rs` lists the module's real children. (e) the `int` row of `renames.tsv` names `src/runtime.rs`; `DigitalNetSpec::analog_windows` keeps its owner in `bind.rs`; `single_body::Alone` and `backend_pair::Both` keep the names of their types (noted, not renamed). **Fix round 2 (P21-R1 to R3)**: (R1) nine mentions the sweep made false are restored: the ngspice card `V1` (`source_host/host.rs` four lines, `analyses/tf.rs`), the MSL module `Obs`, the type `FlakyConductance` of `mixed_design.rs` (not `ProtocolFlakyConductance`), the export key `delay_tline_ac`; and the divider's output `v_mid` in the derivative notation of three solver test files. The whole comment diff of the sweep (about 450 changed names) was re-read by pair; that sentence was wrong: fix round 3 found and corrected the pairs it did not cover (see below), the device-fixture shape docs name the type that `module::<T>("Name")` registers. The guard now counts the literals of test code as live (they hold MSL sources, ngspice cards and export keys, the sources of other languages) beside code, `.msl` text and raw strings; a plain literal of product code is a message and is judged; a unit test pins both sides. (R2) the `ShapeBuffer::shape` `compile_fail` doctest spells `ShapeBuffer` and is pinned to `E0597`, the borrow it shows. (R3) the developer-facing assert texts `"ShapeBuffer: ..."` (`abi/src/shape.rs`) and `propose_time_step`/`reject_time_step` (`step_fold.rs`) are renamed, as fix round 1 said they were. **Fix round 3 (P21-R2-1, P21-R2-2)**: the pairs the sweep got wrong are corrected: the `SAFETY` comments of `abi/src/thunk.rs` name `raw::CallEval`/`raw::CallReact` (the pointee), not the lenses; `Statement::Expression` in `exits.rs`; `RuntimeReal` in `runtime/real.rs`; `AnalysisContext::..` in `solver.rs` and `context_init.rs`; `RawShape::cell_lens` in `device.rs`; the Book block tag `diag` in `tests/book/support/inventory.rs`; the netlist names of `analyses/tf.rs` are written outside backticks. Every comment pair of the sweep whose old name has two or more new names in `renames.tsv` (153 old names, 134 changed pairs) was then read in context, with its verdict, in `.specs/features/code-clarity/sweep_pairs.tsv`; those not in that file have one new name and the crate decides nothing. The guard now lets the plain literals of test code keep a name live only for the comments of test files: a stale test message no longer shields a product comment (unit test with a test literal, a test comment and a product comment). Gates are in the commit message of the fix. **Fix round 4 (P21-R3-1)**: the twelve `ElaboratorScope::x` comments name the part that owns `x`: `ValueScope::{let_sources, unrolled, decisions, keys, loops, pending}`, `AnalogScope::{conditions, in_analog_block, values}`, `DigitalScope::handles` (`AnalogScope::values` in `analog/symbolic.rs` too: `ElaboratorScope::values` exists but is the `ValueScope`, not the expansion environment the line means). The class is now checked mechanically: `every_member_path_of_a_comment_names_a_member_of_its_type` (`tests/naming.rs`, over the new module `member_paths.rs`, `DeclaredMembers`) parses every `.rs` file with `syn`, records for each struct, enum, union, trait and type alias of the workspace its fields, variants, the `fn`s, consts and associated types of every impl block in any file (trait impls included, and the members of a workspace trait the type implements; an alias resolves to its target; `#[derive(Default, Clone, PartialEq)]` give `default`, `clone`, `eq`), and fails on every backticked `Type::member` of a comment or doc comment (cut by `SourceSegments`) whose `Type` the workspace declares and has no such member. In a path the first capitalised segment is the type (`crate::x::Type::member`, `Type<'d>::member`, `Type::<T>::member`); `Self` is skipped. What is not judged: a type the workspace does not declare (std, faer, serde, cranelift, and retired names, which `no_renamed_name_survives_in_a_comment` covers); `Option` (`DeclaredMembers::EXTERNAL_NAMES`, std); a pair MSL spells or declares (the paths, enum variants, struct fields and impl `fn`s/consts of `.msl` files, raw-string literals and the literals of test code, which hold the MSL sources of tests); five MSL forms comments write as examples with no MSL text behind them (`DeclaredMembers::MSL_EXAMPLE_PATHS`, each with its reason: `Enum::Variant`, `Phase::Data`, `Point::default`, `Pair::new`, `Owner::WIDTH`). Limits, written down: a type name declared twice is judged against the union of the members of every declaration (a member of the wrong same-named type passes); a member that exists on the named type passes even when the prose means another type's (as `ElaboratorScope::values` did); members made by a macro, a blanket impl or a derive other than the three are unknown (none is cited today); a lowercase `module::item` path and `Type::{a, b}` groups are not judged. The first run found 130 references (115 after counting MSL texts' paths, 99 after reading MSL declarations): 85 were stale names renamed for the Rust item they cite and are corrected to the true owner (`PlanMode::*` ×14 and `PlanSource::*` ×8 in plan/transpile, `PlanPins::*` ×5, `ChildValue::Expression` ×7, `Text::identifier` ×7, `StructureLowering::*`/`FunctionLowering::*`/`StructureTables::*` ×11 in place of the gone `Elaboration::*`, `TableCell::*` ×6, `EngineOutcome`/`EngineMode`/`SideOutcome` ×5, `AnalogReference::index` ×3, `Stamp::RightHandSide` ×4, `Expression::Param`, `Expression::OptionPart`, `DigitalReaction::on`, `WalkValue::Unread`, `ReflectedBlock::node` ×2, `DesignBuilder::build`, `ModuleTyping::binding_type`, `RawShape::cell_lens`, `NgspiceReference::Skipped`, `NanSource::eval`, `ConstEval::value`; the two `DcSolver::solve_*_stepping` links name `GminStepping::converge` and `SourceStepping::converge`, the strategies that ramp the scales); 3 were std's `Option` (13 before MSL texts were counted) and one `PiController::default` from a derive (both now understood by the check); the five example forms above are listed. Reading the sweep's pairs again found three more stale names the check cannot see (their owner is not a declared type): `Cell` (`TableCell`) in `api/tests/root_surface/host_ii.rs`, `Walk::analog` (`InterpreterWalk::analog`) in `interpreter/src/walk.rs`, `Index` (`ControlIndex`) in `runtime/control.rs`; corrected. `.specs/features/code-clarity/sweep_pairs.tsv` is regenerated with a `line` and a `checked` column: `read` (95 rows, read in context in this round, the verdict that reader's; the 14 `Scope` rows carry their true verdict, 12 wrong in the sweep and corrected, 2 right) or `mechanical` (39 rows that write `New::member`, proved by the member check, which proves the member exists on the named type, not that the type is the one meant). The round-3 template sentence is gone. Unit tests: a planted unresolved member (`Lowering::pending` where `Lowering` holds `values`) and a planted unknown variant are found while fields, variants, methods, trait members, consts, aliases and turbofish paths resolve; MSL declarations and a derive resolve while an undeclared variant in the same test file is found; a workspace plant (`ElaboratorScope::loops` restored in `value/control.rs`) fails the guard. Comments only outside the guards crate; no allowance added.

**Tests**: integration
**Gate**: quick

**Commit**: landed as `refactor(code-clarity): T140 docs-name check judges composite spans and variant tables; comment sweep`, `test(guards): naming allowances are deleted, the naming guards are strict` and `feat(guards): T140 no renamed name survives in a comment`

---

### Phase 22 tasks: B10 Words, front end

### T141: Doc comments: `msl/` and `pom/`

**What**: A `///` on every struct, enum, trait, alias, method and function of the two directories, and on each field and variant whose meaning its name and type do not give: what it is for; for a method, what it returns or changes; a non-evident block says why and cites its rule (CC-10 AC 3).
**Where**: `crates/piperine-language/src/pom`
**Depends on**: T140
**Reuses**: the scan's doc flag
**Requirement**: CC-10
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] The two directories have no row in the documentation allowance
- [x] No comment restates its line (the Verifier reads a sample)
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(language): comment the syntax and the object model`

---

### T142: Doc comments: `types/`

**What**: The same for `types/`.
**Where**: `crates/piperine-language/src/types`
**Depends on**: T141
**Reuses**: T141
**Requirement**: CC-10
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `types/` has no row in the documentation allowance
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(language): comment the type checker`

---

### T143: Doc comments: `elaboration/`; the crate denies missing docs

**What**: The same for `elaboration/`, `refusal` and the crate root; `#![deny(missing_docs)]` in `lib.rs`.
**Where**: `crates/piperine-language/src/elaboration`
**Depends on**: T142
**Reuses**: T141
**Requirement**: CC-10 (AC 1, AC 2)
**Lane**: F
**Executor**: Sonnet

**Done when**:

- [x] `piperine-language` has no row in the documentation allowance and builds under `#![deny(missing_docs)]`
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(language): comment the elaboration and deny missing docs`

---

### Phase 23 tasks: B10 Words, back end

### T144: Doc comments: `piperine-ir`

**What**: The same for `piperine-ir` (139 methods, 32 types, 393 fields and variants at the inventory; `model/` first); `#![deny(missing_docs)]`.
**Where**: `crates/piperine-ir/src`
**Depends on**: T140
**Reuses**: the scan's doc flag
**Requirement**: CC-10
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The crate has no row in the documentation allowance and denies missing docs
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(ir): comment the object model and deny missing docs`

---

### T145: Doc comments: abi, plan, project, numbers

**What**: The same for `piperine-abi` (the 89 role and flag constants of `raw/constants.rs` among them), `piperine-plan`, `piperine-project`; `#![deny(missing_docs)]` in each (`piperine-numbers` has it).
**Where**: `crates/piperine-abi/src`
**Depends on**: T144
**Reuses**: T144
**Requirement**: CC-10
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The four crates have no row in the documentation allowance and deny missing docs
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(abi): comment the contract and deny missing docs`

---

### T146: Doc comments: the three solver crates

**What**: The same for `piperine-analog-solver`, `piperine-digital-solver` and `piperine-solver` (whose `lib.rs` has no doc at all today); `#![deny(missing_docs)]` in each.
**Where**: `crates/piperine-solver/src`
**Depends on**: T145
**Reuses**: T144
**Requirement**: CC-10
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] The three crates have no row in the documentation allowance and deny missing docs
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(solver): comment the solvers and deny missing docs`

---

### T147: Doc comments: transpile, interpreter, api, cli, parity, the support crates

**What**: The same for the remaining crates; `#![deny(missing_docs)]` in each.
**Where**: `crates/piperine-api/src`
**Depends on**: T146
**Reuses**: T144
**Requirement**: CC-10
**Lane**: K
**Executor**: Sonnet

**Done when**:

- [x] No crate but `piperine-language` has a row in the documentation allowance; every crate denies missing docs
- [x] Gate check passes: Quick

**Tests**: none
**Gate**: quick

**Commit**: `docs(api): comment the host library and deny missing docs`

---

### Phase 24 tasks: B10 Structure words and the last guards

### T148: A comment cites a rule, not a feature

**What**: Replace each feature requirement id and task id in a doc comment by the spec rule (`§n`) where one exists (Q18); `MD-n` stays; an id with no spec rule is listed in `allowances/<crate>/requirement_tags.tsv` with the reason. Adds `no_feature_or_task_id_in_a_doc_comment`.
**Where**: `crates/piperine-repository-guards/tests/documentation.rs`
**Depends on**: T143, T147
**Reuses**: findings.md §1.3, last paragraph
**Requirement**: CC-10 (AC 3)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `no_feature_or_task_id_in_a_doc_comment` passes under `**Run documentation**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `docs: comments cite the spec rule in place of feature ids`

---

### T149: Every `lib.rs`: purpose, module map, data path

**What**: Each crate's `lib.rs` opens with its purpose in the macro flow (or the crates it supports), its module map and its data path (input type → stages → output type), and the entry point calls the stages in that order; the stale texts of `piperine-parity` and `piperine-ir` are corrected. Adds `every_crate_states_its_data_path_with_existing_types`; the `structure` allowances are deleted.
**Where**: `crates/piperine-repository-guards/tests/structure.rs`
**Depends on**: T148
**Reuses**: `piperine-transpile`'s and `piperine-plan`'s crate docs
**Requirement**: CC-01, CC-08 (AC 1)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `every_crate_states_its_purpose_and_module_map` and `every_crate_states_its_data_path_with_existing_types` pass under `**Run structure**` with no allowance
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `docs: every crate states its purpose, map and data path`

---

### T150: `ARCHITECTURE.md` and the Book's organization chapter

**What**: Write `ARCHITECTURE.md`: the whole path `.msl → POM → types → elaboration → IR → plan → transpile/interpreter → ABI → solver → api → cli` with the owner type of each step, the crates and their one purpose, the guards. The Book's "How Piperine is organized" and `CLAUDE.md`'s pipeline and crate table say the same names. Adds `the_architecture_document_names_every_step_and_owner`.
**Where**: `ARCHITECTURE.md`
**Depends on**: T149
**Reuses**: `CLAUDE.md` "Pipeline"
**Requirement**: CC-08 (AC 2)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `the_architecture_document_names_every_step_and_owner` passes under `**Run structure**`: every type the document names exists in the crate it says
- [x] `every_block_of_the_book_has_one_row` passes under `**Run book**`
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `docs: the architecture, one path with an owner per step`

---

### T151: The doc guard is strict

**What**: Delete the documentation allowances; `every_item_is_documented` holds for every private and public item outside test code.
**Where**: `crates/piperine-repository-guards/tests/documentation.rs`
**Depends on**: T150
**Reuses**: T7
**Requirement**: CC-10 (AC 1, AC 2)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `every_item_is_documented` and `every_crate_denies_missing_docs` pass under `**Run documentation**` with no allowance
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(guards): every item carries a doc comment`

---

### Phase 25 tasks: B11 Close

### T152: The allowances hold only the language's exceptions

**What**: Every allowance file is gone or holds only what the spec's edge cases name (`main`, the `extern "C"` functions, generated-code `#[allow]` strings, requirement tags with no spec rule); every worklist row has a verdict; `owners.tsv` matches the tree.
**Where**: `crates/piperine-repository-guards/allowances`
**Depends on**: T151
**Reuses**: T6, T8
**Requirement**: CC-04, CC-06, CC-07
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `no_free_function_outside_the_language_exceptions`, `an_inherent_impl_lives_with_its_type`, `every_owner_of_the_design_exists_and_has_its_methods`, `no_allow_hides_a_design_problem` pass under `**Run ownership**`
- [x] The four `worklists` tests pass with no open row
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `test(guards): the allowances are the language's exceptions`

---

### T153: The numbers after

**What**: Write `suite-report.md` `## After` the way T8 took `## Before` (the census and the run seconds per crate, measured in the one full-suite run of T155), with the difference per crate; add `the_suite_report_has_before_and_after`.
**Where**: `.specs/features/code-clarity/suite-report.md`
**Depends on**: T152
**Reuses**: T8
**Requirement**: CC-12 (AC 6)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `the_suite_report_has_before_and_after` passes under `**Run suite**`: both tables, the same rows, test count, target count and run time
- [x] Gate check passes: Quick

**Tests**: integration
**Gate**: quick

**Commit**: `docs(specs): the suite before and after code-clarity`

---

### T154: Tracking files say what is true

**What**: `CLAUDE.md` and `AGENTS.md` (crates, pipeline, tests, the guards crate, gate commands), `ROADMAP.md` (code-clarity closed; `spec-closure` receives the refusal table, S9 and the items logged on this file's Handoff), `GAPS.md` (rows this feature closed leave), `.specs/STATE.md` Handoff, spec.md's traceability table (12 requirements, each mapped to its tasks).
**Where**: `CLAUDE.md`
**Depends on**: T153
**Reuses**: -
**Requirement**: CC-01
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [x] `cargo test -p piperine-repository-guards` passes (the structural tracking guards among them)
- [x] spec.md's coverage line reads 12 total, 12 mapped
- [x] Gate check passes: Build

**Tests**: none
**Gate**: build

**Commit**: `docs: tracking files after code-clarity`

---

### T155: Final verification: the full suite, once

**What**: Run the Final gate: `cargo test --workspace`; `cargo test -p piperine-parity -- --nocapture` with ngspice; `env -u PIPERINE_NGSPICE cargo test -p piperine-parity`; the buck targets by name; `check_proofs.py code-clarity`; `check_proofs.py <feature>` for every feature that has `## Checks`. Record the results on the Handoff; a red proof of another feature is fixed by a `repoint` row, never by editing its claim.
**Where**: `.specs/features/code-clarity/tasks.md`
**Depends on**: T154
**Reuses**: the skill's `check_proofs.py`
**Requirement**: CC-09, CC-12 (AC 5)
**Lane**: single
**Executor**: Sonnet

**Done when**:

- [ ] Every command exits 0; the 7 twin goldens and the transpile goldens differ from the base only as design.md "What may move" lists (`git diff <base> --stat` of the golden directories in the commit body)
- [ ] No `ToleranceContract` or `contract.rs` line changed since the base
- [ ] Gate check passes: Final

**Tests**: integration
**Gate**: final

**Commit**: `test: code-clarity final verification`

---

## Checks

**C1** - Every crate's `lib.rs` opens with its purpose in the macro flow and its module map, and a test fails on a crate without it. (CC-01, AC 1; T6, T149)
Proof: run structure | test every_crate_states_its_purpose_and_module_map ... ok

**C2** - Each module holds one concern named by the module; none is `utils`, `helpers`, `misc`, `common`, `core`, `base` or `entry` outside test support, and no file is named `mod.rs`. (CC-02, AC 1; T125, T137)
Proof: run structure | test no_module_is_named_for_no_concern ... ok
Proof: run structure | test no_file_is_named_mod_rs ... ok

**C3** - The dependency graph is the documented one, and no type the inventory found in two crates is declared twice. (CC-03, AC 1; T5, T29, T51, T52)
Proof: run boundaries | test the_dependency_graph_is_the_documented_one ... ok
Proof: run boundaries | test no_type_of_the_inventory_is_defined_in_two_crates ... ok

**C4** - No non-test module defines a free `fn` other than `main` and the `extern "C"` functions of the ABI, and a new one fails the guard. (CC-04, AC 1; T6, T152)
Proof: run ownership | test no_free_function_outside_the_language_exceptions ... ok

**C5** - Each function the inventory moved is a method of the owner the design names. (CC-04, AC 2; T6, T152)
Proof: run ownership | test every_owner_of_the_design_exists_and_has_its_methods ... ok

**C6** - No declared type, method, field, variant, const or module name holds a part that is neither a word nor a glossary term. (CC-05, AC 1; T7, T140)
Proof: run naming | test every_declared_name_is_words_or_glossary ... ok

**C7** - A type has one purpose: its inherent `impl` blocks live with it (`Checker` and `Elaboration` are no longer spread over 54 and 67 files), and no bare type name is declared twice. (CC-05, AC 2; T76, T99, T131, T134)
Proof: run ownership | test an_inherent_impl_lives_with_its_type ... ok
Proof: run naming | test no_bare_type_name_is_declared_twice ... ok

**C8** - Every function over 60 lines of the inventory was split or kept with a written reason, and no `#[allow]` hides a design problem; there is no length limit (spec Assumption 9). (CC-06, AC 1; T8, T152)
Proof: run worklists | test every_long_function_of_the_inventory_has_a_verdict ... ok
Proof: run ownership | test no_allow_hides_a_design_problem ... ok

**C9** - A trait with one implementor is removed or carries its reason, and logic that was repeated has one owner: `P0001` is worded in one place and each refused form has one row. (CC-07, AC 1; T15, T21, T22, T32)
Proof: run worklists | test every_single_implementor_trait_is_removed_or_justified ... ok
Proof: run refusals | test p0001_is_worded_in_one_place ... ok
Proof: run refusals | test every_refused_form_has_a_row ... ok
Proof: run refusals | test the_unswept_count_only_shrinks ... ok

**C10** - Each crate's `lib.rs` states its data path with types that exist in the crate. (CC-08, AC 1; T149)
Proof: run structure | test every_crate_states_its_data_path_with_existing_types ... ok

**C11** - `ARCHITECTURE.md` shows the whole path from `.msl` to the cli with the owner type of each step, and each named type exists. (CC-08, AC 2; T150)
Proof: run structure | test the_architecture_document_names_every_step_and_owner ... ok

**C12** - The twin goldens, the transpile goldens and the Book's rows are what they were, outside design.md "What may move"; no tolerance changed. (CC-09, AC 1; T155)
Proof: run twins | test the_two_backends_print_the_same_bytes ... ok
Proof: run golden | test the_five_core_bodies_print_as_the_golden_files ... ok
Proof: run book | test every_block_of_the_book_has_one_row ... ok
Proof: `cargo test -p piperine-parity --test parity`

**C13** - A renamed public item of `piperine-api` is followed by the Book, the examples and the tests. (CC-09, AC 2; T136)
Proof: run book | test every_row_names_an_existing_test ... ok
Proof: `cargo test -p piperine --test book`

**C14** - Every struct, enum, trait, alias, method and function outside test code carries a doc comment, public or private. (CC-10, AC 1; T151)
Proof: run documentation | test every_item_is_documented ... ok

**C15** - Every crate builds under `#![deny(missing_docs)]`. (CC-10, AC 2; T143, T147)
Proof: run documentation | test every_crate_denies_missing_docs ... ok

**C16** - A doc comment cites a spec rule or an `MD-n`, not a feature or task id. (CC-10, AC 3; T148)
Proof: run documentation | test no_feature_or_task_id_in_a_doc_comment ... ok

**C17** - No renamed name survives in a comment. (CC-10, AC 4; T140)
Proof: run naming | test no_renamed_name_survives_in_a_comment ... ok

**C18** - `P0001` does not name a milestone. (CC-09 as amended by spec Assumption 8; T16)
Proof: run refusals | test p0001_does_not_name_a_milestone ... ok

**C19** - A user function declares a named variadic parameter and is called with fields, by the rules `emit` follows, in the spelling every named argument has (`name: value`); an analysis kind is written `Analysis::Dc`; no `!` form parses; `Option`, `Range` and `Iterator` are declarations of `std`; each special case kept has its written reason. (CC-11, AC 1; T102, T110, T111, T116, T117, T122, T123)
Proof: run variadics | test a_user_function_declares_and_calls_a_named_variadic ... ok
Proof: run variadics | test a_user_wrapper_forwards_its_fields ... ok
Proof: run variadics | test a_bang_form_is_a_parse_error ... ok
Proof: run stddecl | test option_range_and_iterator_are_std_declarations ... ok
Proof: run stddecl | test every_kept_special_case_has_its_written_reason ... ok
Proof: run stddecl | test an_analysis_kind_is_written_with_its_enum ... ok
Proof: run variadics | test an_optional_parameter_wins_over_a_field_of_its_name ... ok

**C20** - Every builtin the user can name is declared in `std`; the compiler finds none by its spelling; every method of Appendix H resolves to a `std` declaration. (CC-11, AC 2; T114, T123)
Proof: run stddecl | test every_builtin_is_declared_in_std ... ok
Proof: run stddecl | test no_std_item_is_found_by_its_spelling ... ok
Proof: run stddecl | test every_method_of_the_appendix_catalogue_is_declared_in_std ... ok
Proof: run stddecl | test include_str_is_a_std_function ... ok

**C21** - The spec's revision note names each special case removed, and the Book's rows follow. (CC-11, AC 3; T114, T121)
Proof: run specstructure | test the_revision_note_names_every_special_case_removed ... ok
Proof: run book | test every_row_names_an_existing_test ... ok

**C22** - `emit` as a function writes the records `emit!` wrote, and `finish` and `check` write `sim` and `checks` as before: no run computes anything else. (CC-11, AC 4; T118, T119)
Proof: run srcio | test emit_writes_the_records_it_wrote_before ... ok
Proof: run srcio | test finish_and_check_are_the_writers_of_the_reserved_streams ... ok
Proof: run srcio | test a_user_wrapper_over_emit_writes_the_record ... ok

**C23** - The inventory measured the suite: targets, tests, run time, duplicates, obsolete pins, uncited tests, duplicated helpers. (CC-12, AC 1; done in `findings.md` §3)
Proof: `grep -q '^## 3. The test suite (CC-12)' .specs/features/code-clarity/findings.md`

**C24** - Where two tests proved one rule one is kept, and a removed prose pin is recorded with the check it retired. (CC-12, AC 2; T9 to T14, T90)
Proof: run worklists | test every_duplicate_of_the_inventory_has_a_verdict ... ok
Proof: run ledger | test every_retired_check_is_recorded ... ok

**C25** - No crate has more targets than the plan (75 link steps, from 375), and each target opens with its scope header. (CC-12, AC 3; T35 to T39, T64 to T68, T86 to T89)
Proof: run suite | test no_crate_has_more_targets_than_its_plan ... ok
Proof: run suite | test every_integration_target_declares_its_scope ... ok

**C26** - Test helpers are methods of fixture types and live once: no free helper, no support shared by `#[path]`, no `#[allow]` in test code. (CC-12, AC 4; T34, T63, T66, T91)
Proof: run ownership | test no_free_helper_function_in_test_code ... ok
Proof: run suite | test no_test_support_is_shared_by_path ... ok
Proof: run suite | test no_allow_in_test_code ... ok

**C27** - Every proof of every feature and every Book inventory row names a test that exists, and the parity oracles are not reduced. (CC-12, AC 5; T4, T155)
Proof: run ledger | test every_proof_names_a_test_that_exists ... ok
Proof: run ledger | test every_inventory_row_names_a_test_that_exists ... ok
Proof: run ledger | test the_parity_oracles_are_not_reduced ... ok

**C28** - The suite's test count, target count and test run time are reported before and after; build time is not measured (user, 2026-11-26: "O build não precisa de métrica... Tá de boa"; "O importante é menor tempo de testes (conjunto mais bem dimensionado deles)"). (CC-12, AC 6; T8, T153)
Proof: run suite | test the_suite_report_has_before_and_after ... ok

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** the suite report has no build-time column; test run time is the key metric (user 2026-11-26: "O build não precisa de métrica... Tá de boa"; "Tempo e build é muito relativo... O importante é menor tempo de testes (conjunto mais bem dimensionado deles)"). The before `Run s` values come from findings.md §3.1 (2 202 s); T155 measures the after value in its single full-suite run.
**Base:** `main` at 93c831ffc holds `generics` phase E (a8968de11) and no other feature is landing code; branch `feature/code-clarity` starts there (spec Assumption 2). The decision is MD-85 in `.specs/STATE.md`.
**Questions answered:** the five of design.md are answered (spec Assumptions rows 13 to 17): OQ1 `name: value` fields and forwarding; OQ2 `RecordValue` and `RecordFields`; OQ3 `piperine-language` and `piperine-interpreter`; OQ4 `Analysis::Dc` and `is_static()`; OQ5 the serde derives stay.
**Progress:** T1 to T155 done (doc-comments merged at 827a0f812; build fix 7d147ec5b); the Verifier is next.

**T102 guards** (`std_declarations`, allowances `allowances/piperine-lang/{builtins_not_declared_in_std,std_items_found_by_spelling,appendix_h_methods_not_declared_in_std}.tsv`): 51 builtin rows outside the closed set (S17's 12 primitives plus S10's `Fn` and `Nature`); 290 string comparisons in 68 files, measured on the tree after T101 (fix rounds 1 and 2). It counts: an `==`/`!=` with a literal, also inside `Some(..)`, a tuple or an array; every literal in `matches!`; a pattern holding a string literal anywhere (`"x"`, `Some("x")`, `(a, "x")`, a struct, slice or alternation pattern) in a `match` arm, `let`, `let .. else`, `if let` and `while let`; a literal argument of the lookup helpers that compare it with an item the language provides: `derives`, `builtin`, `builtin_member`, `builtin_method`, `is_core_primitive`, `builtin_functions`, `is_listed`, `names` (a task that meets another adds it to `LOOKUP_HELPERS`). It skips `pom/language_items.rs` and `cfg(test)`/`cfg(all(test, ..))` modules. It is a measure of those forms, not findings.md §2.1's own "about 220 in 60 files" (a literal passed to any other call, such as `ends_with("f64")`, is not counted); 75 Appendix H rows (H.1 13, H.2 32, H.3 2, H.4 9, H.5 7, H.6 2, H.7 10), none declared in `std` yet. The kept reasons are `//!` lines `Kept S10:` to `Kept S20:` at the top of `std/lib.msl`. Departures: the guard types live in `std_declarations.rs` itself (a fixtures crate may not depend on the guards crate, `dependency_graph`); `lib.msl.pre` of the frozen preformat fixture carries the same doc lines as the shipped `lib.msl`; the glossary gained no `h` (fix round 1: dropped, the 19 rows restored); five planted self-tests have `uncited_tests.tsv` rows. Departure: the builtin guard's closed set also holds `Fn` and `Nature` (design.md keeps them, S10), which T114 lists with the primitives.

**T103** (`std/traits.msl`): `builtins_not_declared_in_std.tsv` 32 rows (the 16 traits and the 3 `Repr` members closed); `std_items_found_by_spelling.tsv` 241 comparisons in 57 files; Appendix H rows 75, unchanged (T112 owns them). The T100 rows "trait with default type parameters" and "trait bound satisfied by the compiler" check now (table below). For T104 to T109: a library item the compiler needs is a `LanguageItem` (variant, `path`, `is_declared_by`, `ALL`) and is read during resolution as well as after; a test `std` that names a library trait builds with `PomSource::with_traits` or `StdCrate::with_traits`; a Part VII file is fenced verbatim, gets a Sources row and Index rows (`tests/std/library.rs` maps an Index entry `§22.k` to its namespace); `index.md` §0.11 takes one row per special case removed.

**T100 contract (what `std` can declare today)**, target `std_declarations` (`crates/piperine-lang/tests/std_declarations.rs`, the lang plan 15 to 16; fixture `StdCrate`, `piperine-lang-fixtures/src/std_crate.rs`):

| Form | Test | Today | Owner |
|---|---|---|---|
| inherent `impl` on a primitive, in `std` only | `an_inherent_impl_on_a_primitive_type_checks_in_std` | checks today (check and elaboration) | none |
| `extern "intrinsic" fn` (free) | `an_extern_intrinsic_function_declares_in_std_and_only_there_but_a_call_is_refused_p0001` | declaration checks in `std`, `E0125` elsewhere; a call is `P0001` "`extern` function" - missing | T101 (the five), T105 (the rest) |
| `extern "intrinsic"` on a method | `an_extern_intrinsic_method_is_found_by_the_ordinary_lookup_and_lowers_by_its_binding` (T112; was `an_extern_intrinsic_method_is_refused_p0001`) | missing: `P0001`. T112: checks, found by the ordinary lookup and lowered by its binding | T112 |
| `extern "intrinsic"` on a module | `an_extern_intrinsic_module_is_refused_p0001_where_it_is_used` | declaration checks; placing it is `P0001` "`extern` module" (any ABI string) - missing | T107 |
| trait with default type parameters | `a_trait_with_default_type_parameters_declares_and_an_omitted_argument_takes_its_default` (T103; was `..._but_an_omitted_argument_is_refused_p0001`) | declaration and `impl Plus<u8, u8> for u8` check; `impl Plus for u8` (omitted defaults) is `P0001` "`trait` item used as a type" - missing. T103: checks (`Self` in a trait is the implementing type) | T103 |
| generic method with an `Fn` bound | `a_generic_method_with_an_fn_bound_checks_and_elaborates` (T113; was `a_generic_function_with_an_fn_bound_checks_but_a_generic_method_is_refused_e0180`) | free `fn apply<F: Fn(..)>` checks; on a method `E0180` (`E0181` for an untyped closure on a user type); any generic method, bound or not, is `E0180` - missing. T113: checks and elaborates | T113 (first needed by T112's generic rows) |
| trait bound satisfied by the compiler | `a_trait_bound_the_compiler_satisfies_checks_and_refuses_by_e0187` | `T: Repr` checks (u8) and refuses `str` by `E0187`; `T: BitAnd` is `E0161` "not a trait" until declared. T103: `T: BitAnd` holds for `bool` and the integers, `T: Shl` for the integers (H.10 rule 3) | `Repr` checks; `BitAnd` etc. T103 (done) |

**§19 rule 11 field types** (test `section_19_rule_11_field_types_are_repr_types_or_str`): the value types of §1 - `bool`, the integers, the floats, `str`, `()`, tuples, arrays, structs, enums, `Option<T>`. All are accepted as an `emit!` field today; all but two are `Repr` (an `in` port of type `Bit<T>` checks). `str` is the spec's one non-`Repr` field type (§1 rule 8). `()` is the exception: `E0112` today and no row in the §2 table. T116 (`RecordValue` for `Repr` types and `str`) must either give `()` a `Repr` of width 0 or refuse it as a field.

**User-approved addition (2026-12-03, "Inclui sim por favor"):** three broken internal links of `docs/spec` (`#38-generics`, `#223-resolved-nets`, `#2231-strength-logic`) repointed to the headings that now hold the content, and the guard `every_internal_link_of_the_specification_names_a_heading_that_exists` (`spec_structure`) added; link targets only, no normative text.
**T155 record (2026-12-05, Sonnet):** `cargo test --workspace`, run per package with `--no-fail-fast`: every package green; 2 467 s of test time against 2 202 s before (the machine was shared with another worker's builds; not re-measured, `suite-report.md`). `piperine-parity` with `--nocapture` and ngspice (`env -u PIPERINE_NGSPICE`): green, 659 tests. Buck targets by name: `buck_whole`, `buck_dpwm`, `buck_control`, `buck_boundary`, `buck_power`, `buck_supervisor`, `buck_closed_loop`, `buck_long`, `buck` (cli) and the root `buck_scenarios` + `book_buck`: green. **Red, not caused by this feature:** `piperine-cli --test book_buck` (`the_buck_block_is_what_the_binary_prints`) fails the `piperine run startup` listing by the last digit of the transient (for example `7.915215e-5` in the Book, `7.915214e-5` printed); it fails the same way on `main` at 827a0f812, and the Book listing is identical to the base 93c831ffc, so a solver change that arrived with main (v0.3.0 step-collapse fix) moved it; it is an on-demand target, and the repin belongs to the user's review (Book change, not made here). `check_proofs.py code-clarity`: 63 pass, 0 fail (C20's proof line names `every_method_of_the_appendix_catalogue_is_declared_in_std`, the test's real name, and its ledger allowance row is deleted). `contract.rs` differs from the base only by the `ContractRejection` helper type of its tests; no tolerance value changed. Golden directories against the base: `git diff 93c831ffc --stat -- crates/piperine-transpile/tests/golden crates/piperine-cli/tests/twins.rs tests/fixtures*` is 6 files, 247 insertions, 244 deletions (identifier renames in the test sources; no fixture file and no golden data file changed).
**Proof pointers after the merges (2026-12-05):** the target merges left 295 proofs of other features naming a test their `Run` line no longer selected; 165 were repointed to a `Run` line that selects them, 11 renames were read and repointed, and the guard `every_proof_names_a_test_that_exists` now applies the `Run` line's name patterns (`PackageTests::selects`, planted self-tests in `test_targets.rs`). The 149 whose test a later feature removed with the behaviour it proved were retired by `repoints/T155.tsv` (`retire` rows, each reason naming the feature, MD number or commit: 96 of 140 by explicit-unknowns MD-78, the rest by the commit that changed the claim), and 21 lone commands that are history-bound or exact counts were retired with their reason in `retired.tsv`; `allowances/proof_ledger.tsv` is empty. **Known pre-existing, not ours:** `piperine-cli --test book_buck` fails the `piperine run startup` block in the last digit (`7.915215e-5` in the Book, `7.915214e-5` printed), the same on `main` at 827a0f812; owner: Book repin (feature/python-host, b3abcd893), pending the user's Book review; it keeps integrated-tests C51, long-run C55 and msl-cli C146 red until that branch merges.
**Dispatched:** batch phases 24-25 (T148-T150, T152-T155; Sonnet, branch `feature/code-clarity-p24`, worktree `../piperine-clarity`), 2026-12-03; paused by the user 2026-12-03 at T153; resumed 2026-12-05 (Sonnet, T153-T155); Verifier (Opus, fresh, phases 24-25 and the T155 proof repair/retire pass, at a1a77c3f2), 2026-12-05
**Walked:** none - the feature has no screen; each story's Independent Test is a guard target of `## Checks`.

**Open questions:** none. OQ1 to OQ5 of design.md were answered by the user on 2026-11-25 (spec Assumptions rows 13 to 17) and are in the tasks: `name: value` fields and forwarding (T115 to T117, T120), `RecordValue` and `RecordFields` (T116), `piperine-language` (T139), `Analysis::Dc` and `is_static()` (T105, T106), the serde derives and the JSON export stay (no task).

---

## Phase Execution Map

```
Phase  1 [single]  T1 … T8  (8 tasks)
Phase  2 [  T   ]  T9 … T14  (6 tasks)
Phase  3 [  F   ]  T15 … T22  (8 tasks)
Phase  4 [  K   ]  T23 … T32  (10 tasks)
Phase  5 [  T   ]  T33 … T40  (8 tasks)
Phase  6 [  F   ]  T41 … T46  (6 tasks)
Phase  7 [  F   ]  T47 … T52  (6 tasks)
Phase  8 [  K   ]  T53 … T62  (10 tasks)
Phase  9 [  T   ]  T63 … T68  (6 tasks)
Phase 10 [  F   ]  T69 … T76  (8 tasks)
Phase 11 [  K   ]  T77 … T85  (9 tasks)
Phase 12 [  T   ]  T86 … T91  (6 tasks)
Phase 13 [  F   ]  T92 … T99  (8 tasks)
Phase 14 [single]  T100 … T102  (3 tasks)
Phase 15 [  F   ]  T103 … T109  (7 tasks)
Phase 16 [  F   ]  T110 … T114  (5 tasks)
Phase 17 [  K   ]  T115 … T123  (9 tasks)
Phase 18 [single]  T124 … T126  (3 tasks)
Phase 19 [  F   ]  T127 … T131  (5 tasks)
Phase 20 [  K   ]  T132 … T136  (5 tasks)
Phase 21 [single]  T137 … T140  (4 tasks)
Phase 22 [  F   ]  T141 … T143  (3 tasks)
Phase 23 [  K   ]  T144 … T147  (4 tasks)
Phase 24 [single]  T148 … T151  (4 tasks)
Phase 25 [single]  T152 … T155  (4 tasks)
```

A batch for one worker is one phase (3 to 10 tasks); two short consecutive phases of one lane may share a worker (6 and 7; 15 and 16; 18 and 19; 21 and 22; 24 and 25). A phase is never split across workers.
