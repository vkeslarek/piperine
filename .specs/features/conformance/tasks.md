# Conformance Tasks

## Execution Protocol (MANDATORY - do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the per-task cycle, check_proofs, the Verifier and the gates, with the one change the user fixed (below): lanes write without cargo and one lane builds.

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/conformance/design.md`
**Spec**: `.specs/features/conformance/spec.md`
**Status**: Draft - the first spec was approved 2026-11-18; its refinement of 2026-12-23, this breakdown and Questions A to D wait for the user
**Starts**: after `spec-closure` (all phases) is on `main`
**Worktree**: `/home/keslarek/Git/piperine-conformance`, branch `feature/conformance`, cut from that `main`. `CARGO_TARGET_DIR=/var/tmp/piperine-target-conformance CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, `PIPERINE_CACHE_DIR=/var/tmp/piperine-cache-conformance`, every cargo run under `nice` and `systemd-run --user --scope -p CPUQuota=300%`.

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run lib**: `cargo test -p piperine-conformance --lib`
**Run conformance**: `cargo test -p piperine-conformance --test conformance`
**Run kit**: `cargo test -p piperine-abi-conformance`
**Run cli**: `cargo test -p piperine-cli --test commands abi_check::`
**Run book**: `cargo test -p piperine --test book`
**Run cli-book**: `cargo test -p piperine-cli --test book`

## Execution model

- **Sonnet implements, Opus the delicate tasks (marked), Opus verifies.** After three failed verifications of one task, Opus takes it over. No Fable phase.
- **Opus implements 20 of the 67 tasks**: T3, T4, T5, T6, T25, T26, T27, T42, T45, T46, T49, T52, T53, T55, T57, T60, T61, T62, T63, T66.
- **Phase 1 is one lane and builds.** No lane of phase 2 opens before T8 is green.
- **Phase 2 is 14 lanes with disjoint files. A lane writes its whole batch and runs no cargo.** Its worktree is `/home/keslarek/Git/piperine-conformance-<lane>`, its branch `conformance/<lane>`, cut from T8's head. It may use the binary `baseline.md` names: `piperine check` freely; `piperine run` once per run case, with `PIPERINE_CACHE_DIR=/var/tmp/piperine-cache-conformance-<lane>`, one at a time, under the CPU cap; and `verilator`, `ngspice` and `cc` on its own files.
- **Phase 3 is the one merge and build lane.** Verifiers and fix rounds come after the build.
- **The full gate runs once**, in T67.
- **Rules every lane brief carries**: no `git stash`, no `reset --hard`, no force-push; never kill a process the lane did not start, never a parent PID; no new test target; no tolerance added or changed; no free function, no macro, a doc comment on every item; a file outside the lane's list is not edited: the lane stops and reports. **The case says what the rule says, never what the binary does; the compiler is not edited in phase 2.**

**Tasks an answer changes.** Question A other than (a): T7, T47, T48, T59. Question B other than (a): T3, T4, T8 and the ledger half of T9 to T42. Question C (b): T56, T64; (c): T56 and T64 dropped, T55 kept. Question D no: T2 stops until the guard or the table is decided.

---

## Test Coverage Matrix

> From `CLAUDE.md` (zero warnings; every target opens with `//!`; no hand-kept list; never weaken an assertion), `target_plan.tsv` (one target per new crate) and the spec's oracles.

| Code layer | Required test type | Coverage expectation | Location pattern | Run command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| `SpecInventory`, `RuleLedger`, `ChangeList`, `ExpressionSet`, readers of tables | unit, with planted faults | each form read, each fault reported | inline `#[cfg(test)]` of `crates/piperine-conformance/src/` | `Run lib` |
| Rules of the specification | cases and cited tests | both sides of each item by its class | `crates/piperine-conformance/{ledger,cases}/` | `Run conformance` |
| Generated cases, galleries, oracles, expressions | integration | every table row; every walkthrough row; every named net | `crates/piperine-conformance/tests/conformance/` | `Run conformance` |
| ABI kit | unit and integration (a C library) | every producer row of `abi.tsv`: one conforming, one broken | `crates/piperine-abi-conformance/` | `Run kit` |
| `abi-check` command | integration (child process) | output, order, exit codes | `crates/piperine-cli/tests/commands/abi_check.rs` | `Run cli` |
| Loader by path | the existing tests of the loader | texts unchanged | `crates/piperine-transpile/` | the crate's targets |
| Specs, reviews, findings | none of their own | the guard and the validators read them | `.specs/features/conformance/` | - |
| Book and documents | listing tests and guards | each listing held to the binary | `tests/book/` | `Run book` |

## Gate Check Commands

| Gate | When | Commands |
| ---- | ---- | -------- |
| lane | each task of phase 2 | no cargo. `check_commit.py --message` before each commit; the lane's cases tried with the binary |
| phase | T1 to T8, T57 to T66 | the Build line, then the `Run` lines of the targets the phase touched (T57, T60: reading tasks, the validators only) |
| full | T67, once | the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace`; the buck stage of that README; `check_proofs.py conformance`; `validate_verification.py conformance` |

---

## Execution Plan


### Phase 1: Preconditions and contract (one lane, serial commits, builds at T8)

Everything two lanes would otherwise both edit: registrations, `mod` lines, row and case formats, the kit's types. After T8 no lane edits those files.

```
T1 -> T2
T2 -> T3
T3 -> T4
T4 -> T5
T2 -> T6
T2 -> T7
T4 -> T8
T5 -> T8
T6 -> T8
T7 -> T8
```


### Phase 2: The lanes (14, parallel, no cargo)

Each lane starts from T8's head. Tasks of one lane that share a file are written in number order by one agent; the arrows are the dependencies of content.

```
T45 -> T46
T47 -> T48
T51 -> T52
T52 -> T53
T53 -> T54
```

| Lane | Tasks | Files (only this lane edits them after T8; paths inside `crates/piperine-conformance/` unless a crate is named) |
| ---- | ----- | ----- |
| values-1 | T9 to T11 | `ledger/values_1.tsv`, `cases/values_1/` |
| values-2 | T12 to T14 | `ledger/values_2.tsv`, `cases/values_2/` |
| carriers | T15, T16 | `ledger/carriers.tsv`, `cases/carriers/` |
| structure | T17 to T20 | `ledger/structure.tsv`, `cases/structure/` |
| behavior | T21 to T24 | `ledger/behavior.tsv`, `cases/behavior/` |
| execution | T25 to T28 | `ledger/execution.tsv`, `cases/execution/` |
| library-1 | T29 to T31 | `ledger/library_1.tsv`, `cases/library_1/` |
| library-2 | T32 to T34 | `ledger/library_2.tsv`, `cases/library_2/` |
| appendices | T35 to T39 | `ledger/{appendices,codes}.tsv`, `cases/appendices/` |
| galleries | T40 to T42 | `ledger/gallery_{d,e,f}.tsv`, `tests/conformance/gallery_{d,e,f}.rs` |
| generated | T43 to T46 | `src/{placement,signatures,expressions}.rs`, `tests/conformance/{generated_grammar,generated_library,expressions}.rs` |
| oracles | T47 to T50 | `oracle/`, `tests/conformance/{oracle_digital,oracle_mixed,unsettled}.rs`, the header of one parity test |
| abi-kit | T51 to T54 | `piperine-abi-conformance/src/`, `piperine-abi/src/verify.rs`, `ledger/abi.tsv`, `src/abi_inventory.rs`, `tests/conformance/abi_ledger.rs` |
| abi-cli | T55, T56 | `piperine-abi-conformance/{tests,fixtures}/`, `piperine-cli/src/{cli,commands}.rs`, `src/commands/abi_check.rs`, `tests/commands/abi_check.rs` |

Each lane also owns `.specs/features/conformance/findings/<lane>.md`. If fewer agents than lanes are at hand, the order of worth is: execution, structure, behavior, abi-kit, abi-cli, oracles, generated, then the rest.

**Merge order in T58**: any; no two lanes edit one file.

### Phase 3: Review, merge and build (one lane)

The first cargo run since T8. T57 is a reading task and comes first, because a wrong row costs nothing to fix before the build.

```
T57 -> T58
T58 -> T59
T59 -> T60
```


### Phase 4: Defects (after the build, at most three lanes)

The size of this phase is known only after T60; its tasks are split there. A build lane of its own per crate group, at most three at once.


### Phase 5: Documents

After the behaviour is final.


### Phase 6: Verification and close

Opus verifies; the full gate runs once.

```
T66 -> T67
```


---

## Task Breakdown


### Phase 1: Preconditions and contract (one lane, serial commits, builds at T8)


#### T1: The census of `main`

**What**: Write `baseline.md`: (1) the head and proof that `spec-closure` is closed there; (2) each row of "The line with spec-closure" confirmed by the test it names, or reported missing; (3) the items of `docs/spec/` counted again by form and by file, and the numbered paragraphs of `docs/abi/`; (4) the names of the day of what the design calls existing (`TestTargets`, `ProofLedger`, `SpecTables`, `CompileCache`, `ExternalLibrary`, `Validator`, `VerifyVerdict`, the gallery harnesses, `per_item.tsv`, `code01_ac3`); (5) versions of `verilator`, `ngspice` and `cc`, and that `digital.cm` loads; (6) free space of `/var/tmp`, at least 35 GB; (7) whether `piperine run <file> --analysis op` prints a failing `require` (on 2026-12-23 it printed none and exited 0, against the help text of `--all-checks`): the first entry of `findings/`. A missing row of (2) stops the feature and is reported.

**Where**: `.specs/features/conformance/baseline.md`
**Also touches**: `.specs/features/conformance/findings/census.md`
**Depends on**: None
**Requirement**: CONF-14 (inventory)
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] seven sections, each with the command that produced it
- [ ] the task lists of this file corrected where a name moved

**Tests**: the existing tests named by the line table pass
**Gate**: phase

**Commit**: `docs(specs): the census of main before conformance`

---


#### T2: Two crates, registered

**What**: Create `piperine-conformance` (test-only) and `piperine-abi-conformance` with empty modules for every file the lanes own, one integration target each, and all shared registrations: workspace members and default members, `DOCUMENTED_ARROWS`, the kept crates, `target_plan.tsv` (one row each), the crate table of `CLAUDE.md` (only with the user's yes to Question D), the arrow of `piperine-cli`, and `piperine-transpile` as a development dependency of the kit (its tests load the C fixtures through the loader). Every `mod` line the lanes need is written here, so that no lane edits a `main.rs`.

**Where**: `crates/piperine-conformance/Cargo.toml`
**Also touches**: `crates/piperine-abi-conformance/`, root `Cargo.toml`, `crates/piperine-cli/Cargo.toml`, `crates/piperine-repository-guards/{data/target_plan.tsv,tests/boundaries/}`, `CLAUDE.md`
**Depends on**: T1
**Requirement**: CONF-14, CONF-17
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every module file of the lanes table exists with its `//!` line
- [ ] each file of the lanes table belongs to one lane

**Tests**: `the_dependency_graph_is_the_documented_one`, `instructions_list_the_kept_crates` and the target plan guard pass
**Gate**: phase

**Commit**: `feat(conformance): the two crates of the conformance suite`

---


#### T3: `SpecInventory`: the items of the specification

**What**: Read rules, Resolution notes and codes from `docs/spec/`, with ids, duplicates told apart, text and fingerprint, as the design states. No list of ids in the source: only the forms.

**Where**: `crates/piperine-conformance/src/inventory.rs`
**Also touches**: nothing else
**Depends on**: T2
**Requirement**: CONF-14, AC 1, 2
**Lane**: contract
**Executor**: **Opus implements** (delicate: a form it misses is a rule nobody sees); another Opus verifies

**Done when**:
- [ ] the counts per file equal those of `baseline.md`
- [ ] fenced code is never read as a rule

**Tests**: unit: each form on a small text; a duplicate id gives `#2`; one changed word changes the fingerprint, reflowed lines do not; the workspace counts
**Gate**: phase

**Commit**: `feat(conformance): read the items of the specification`

---


#### T4: `RuleLedger` and its guard

**What**: Read the tables, join them to an inventory, and report every kind of fault the design lists, all at once. The inventory is a parameter, so the ABI and the galleries use the same guard. Includes the numbers per part (CONF-14 AC 5).

**Where**: `crates/piperine-conformance/src/ledger.rs`
**Also touches**: `crates/piperine-conformance/tests/conformance/ledger.rs`
**Depends on**: T3
**Requirement**: CONF-14, AC 1 to 5
**Lane**: contract
**Executor**: **Opus implements** (delicate: the guard everything else leans on); another Opus verifies

**Done when**:
- [ ] each fault has a planted table that shows it
- [ ] `gap:` rows are looked up in `GAPS.md` with their owner

**Tests**: one planted fault per test: missing item, stale fingerprint, dangling test, dangling case, side with no proof, gap with no owner, `definition` citing a `definition`
**Gate**: phase

**Commit**: `feat(conformance): the ledger of rules and its guard`

---


#### T5: `CaseFile` and `CaseRunner`

**What**: Read a case header, check or run the case, compare with the header, and count the compiled designs (at most 200, as amended).

**Where**: `crates/piperine-conformance/src/case_file.rs`
**Also touches**: `crates/piperine-conformance/src/case_runner.rs`, `crates/piperine-conformance/tests/conformance/cases.rs`, `crates/piperine-conformance/cases/runner/`
**Depends on**: T4
**Requirement**: CONF-15; CONF-19, AC 2
**Lane**: contract
**Executor**: **Opus implements** (delicate: a runner that forgives makes every case worthless); another Opus verifies

**Done when**:
- [ ] a check that did not run is a failure
- [ ] one test per part reports all its broken cases

**Tests**: planted cases, one per outcome: accepted with a diagnostic, refused elsewhere, refused with a second diagnostic, a failing check, a missing check, a run that fails with its code, a file with no header, 121 designs
**Gate**: phase

**Commit**: `feat(conformance): cases written in msl and their runner`

---


#### T6: The kit's types and the loader's path entry

**What**: Write the signatures of `LibraryConformance`, `ConformanceSink`, `ConformanceLine`, `CheckOutcome` with an empty list of checks, and split `ExternalLibrary::at(path, cache)` out of `ExternalLibrary::open` with no change of its behaviour.

**Where**: `crates/piperine-abi-conformance/src/lib.rs`
**Also touches**: `crates/piperine-transpile/src/load/external.rs`
**Depends on**: T2
**Requirement**: CONF-17, AC 4
**Lane**: contract
**Executor**: **Opus implements** (delicate: loading code, the only `unsafe` near this feature); another Opus verifies

**Done when**:
- [ ] `E0372` texts are byte-equal to before
- [ ] no `unsafe` outside `piperine-transpile`'s loader and `piperine-abi`

**Tests**: the existing `E0372` tests unchanged; `at` on an absent file, a text file and `cosim_no_entry` gives the cause
**Gate**: phase

**Commit**: `feat(abi-conformance): the kit's contract and a loader by path`

---


#### T7: `ChangeList` and `OracleRecord`

**What**: The change list of a net from a transient of the MSL twin and from a record file, their comparison, and the record's header (tool version, hash of the twin), with regeneration under `PIPERINE_RECORD_VERILATOR=1`.

**Where**: `crates/piperine-conformance/src/change_list.rs`
**Also touches**: nothing else
**Depends on**: T2
**Requirement**: CONF-05, AC 2 to 5
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the comparison names the net, the first differing tick and both values

**Tests**: unit: equal lists; a later edge; a missing edge; another value; a stale hash; a tool that is absent
**Gate**: phase

**Commit**: `feat(conformance): change lists and recorded oracles`

---


#### T8: Skeleton ledgers and the first build

**What**: Write the skeleton rows of all ledgers from the inventory (item, fingerprint, empty class), split into the files of the lanes table, with the tests that spell an item's id proposed in `note`. Build, run the touched targets, and write the path of the `piperine` binary the lanes will use to `baseline.md`. The guard is red on empty classes until phase 3: its workspace test reads only files whose first line says `# filled`.

**Where**: `crates/piperine-conformance/ledger/`
**Also touches**: `.specs/features/conformance/baseline.md`
**Depends on**: T4, T5, T6, T7
**Requirement**: CONF-14, AC 1
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] 1 row per item, none twice
- [ ] build with zero warnings, touched targets green

**Tests**: the guard over the skeleton finds no missing item
**Gate**: phase

**Commit**: `feat(conformance): the skeleton of the ledgers`

---


### Phase 2: The lanes (14, parallel, no cargo)


#### T9: Rules of §1 to §1.3

**What**: Fill the rows of §1 to §1.3 (about 57 items) in `values_1.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/values-1.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/values_1.tsv`
**Also touches**: `crates/piperine-conformance/cases/values_1/`, `.specs/features/conformance/findings/values-1.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: values-1
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/values_1/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §1 to §1.3`

---


#### T10: Rules of §1.4 and §1.5

**What**: Fill the rows of §1.4 and §1.5 (about 39 items) in `values_1.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/values-1.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/values_1.tsv`
**Also touches**: `crates/piperine-conformance/cases/values_1/`, `.specs/features/conformance/findings/values-1.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: values-1
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/values_1/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §1.4 and §1.5`

---


#### T11: Rules of §1.6 to §2

**What**: Fill the rows of §1.6 to §2 (about 53 items) in `values_1.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/values-1.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/values_1.tsv`
**Also touches**: `crates/piperine-conformance/cases/values_1/`, `.specs/features/conformance/findings/values-1.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: values-1
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/values_1/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §1.6 to §2`

---


#### T12: Rules of §3 to §3.2

**What**: Fill the rows of §3 to §3.2 (about 54 items) in `values_2.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/values-2.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/values_2.tsv`
**Also touches**: `crates/piperine-conformance/cases/values_2/`, `.specs/features/conformance/findings/values-2.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: values-2
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/values_2/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §3 to §3.2`

---


#### T13: Rules of §3.3 to §3.5

**What**: Fill the rows of §3.3 to §3.5 (about 42 items) in `values_2.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/values-2.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/values_2.tsv`
**Also touches**: `crates/piperine-conformance/cases/values_2/`, `.specs/features/conformance/findings/values-2.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: values-2
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/values_2/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §3.3 to §3.5`

---


#### T14: Rules of §3.6 to §3.9

**What**: Fill the rows of §3.6 to §3.9 (about 45 items) in `values_2.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/values-2.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/values_2.tsv`
**Also touches**: `crates/piperine-conformance/cases/values_2/`, `.specs/features/conformance/findings/values-2.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: values-2
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/values_2/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §3.6 to §3.9`

---


#### T15: Rules of §4 and §5

**What**: Fill the rows of §4 and §5 (about 55 items) in `carriers.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/carriers.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/carriers.tsv`
**Also touches**: `crates/piperine-conformance/cases/carriers/`, `.specs/features/conformance/findings/carriers.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: carriers
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/carriers/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §4 and §5`

---


#### T16: Rules of §6 and §7

**What**: Fill the rows of §6 and §7 (about 43 items) in `carriers.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/carriers.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/carriers.tsv`
**Also touches**: `crates/piperine-conformance/cases/carriers/`, `.specs/features/conformance/findings/carriers.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: carriers
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/carriers/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §6 and §7`

---


#### T17: Rules of §8 and §8.1

**What**: Fill the rows of §8 and §8.1 (about 39 items) in `structure.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/structure.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/structure.tsv`
**Also touches**: `crates/piperine-conformance/cases/structure/`, `.specs/features/conformance/findings/structure.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: structure
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/structure/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §8 and §8.1`

---


#### T18: Rules of §8.2

**What**: Fill the rows of §8.2 (about 44 items) in `structure.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/structure.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/structure.tsv`
**Also touches**: `crates/piperine-conformance/cases/structure/`, `.specs/features/conformance/findings/structure.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: structure
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/structure/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §8.2`

---


#### T19: Rules of §8.3 and §8.4

**What**: Fill the rows of §8.3 and §8.4 (about 35 items) in `structure.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/structure.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/structure.tsv`
**Also touches**: `crates/piperine-conformance/cases/structure/`, `.specs/features/conformance/findings/structure.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: structure
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/structure/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §8.3 and §8.4`

---


#### T20: Rules of §8.5 to §9

**What**: Fill the rows of §8.5 to §9 (about 43 items) in `structure.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/structure.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/structure.tsv`
**Also touches**: `crates/piperine-conformance/cases/structure/`, `.specs/features/conformance/findings/structure.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: structure
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/structure/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §8.5 to §9`

---


#### T21: Rules of §10 and §11

**What**: Fill the rows of §10 and §11 (about 47 items) in `behavior.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/behavior.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/behavior.tsv`
**Also touches**: `crates/piperine-conformance/cases/behavior/`, `.specs/features/conformance/findings/behavior.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: behavior
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/behavior/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §10 and §11`

---


#### T22: Rules of §12 and §13

**What**: Fill the rows of §12 and §13 (about 53 items) in `behavior.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/behavior.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/behavior.tsv`
**Also touches**: `crates/piperine-conformance/cases/behavior/`, `.specs/features/conformance/findings/behavior.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: behavior
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/behavior/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §12 and §13`

---


#### T23: Rules of §14 to §14.5

**What**: Fill the rows of §14 to §14.5 (about 37 items) in `behavior.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/behavior.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/behavior.tsv`
**Also touches**: `crates/piperine-conformance/cases/behavior/`, `.specs/features/conformance/findings/behavior.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: behavior
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/behavior/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §14 to §14.5`

---


#### T24: Rules of §14.6 to §14.15

**What**: Fill the rows of §14.6 to §14.15 (about 50 items) in `behavior.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/behavior.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/behavior.tsv`
**Also touches**: `crates/piperine-conformance/cases/behavior/`, `.specs/features/conformance/findings/behavior.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: behavior
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/behavior/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §14.6 to §14.15`

---


#### T25: Rules of §15

**What**: Fill the rows of §15 (about 38 items) in `execution.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/execution.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/execution.tsv`
**Also touches**: `crates/piperine-conformance/cases/execution/`, `.specs/features/conformance/findings/execution.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: execution
**Executor**: **Opus implements** (delicate: time, instants and microsteps: the rules are orders, not programs); another Opus verifies

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/execution/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §15`

---


#### T26: Rules of §16

**What**: Fill the rows of §16 (about 33 items) in `execution.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/execution.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/execution.tsv`
**Also touches**: `crates/piperine-conformance/cases/execution/`, `.specs/features/conformance/findings/execution.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: execution
**Executor**: **Opus implements** (delicate: operating points and held starts); another Opus verifies

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/execution/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §16`

---


#### T27: Rules of §17 and §18

**What**: Fill the rows of §17 and §18 (about 43 items) in `execution.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/execution.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/execution.tsv`
**Also touches**: `crates/piperine-conformance/cases/execution/`, `.specs/features/conformance/findings/execution.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: execution
**Executor**: **Opus implements** (delicate: step acceptance and crossings); another Opus verifies

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/execution/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §17 and §18`

---


#### T28: Rules of §19 to §21

**What**: Fill the rows of §19 to §21 (about 40 items) in `execution.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/execution.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/execution.tsv`
**Also touches**: `crates/piperine-conformance/cases/execution/`, `.specs/features/conformance/findings/execution.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: execution
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/execution/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §19 to §21`

---


#### T29: Rules of §22 and §22.1

**What**: Fill the rows of §22 and §22.1 (about 58 items) in `library_1.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/library-1.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/library_1.tsv`
**Also touches**: `crates/piperine-conformance/cases/library_1/`, `.specs/features/conformance/findings/library-1.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: library-1
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/library_1/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §22 and §22.1`

---


#### T30: Rules of §22.2.1 to §22.2.9

**What**: Fill the rows of §22.2.1 to §22.2.9 (about 49 items) in `library_1.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/library-1.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/library_1.tsv`
**Also touches**: `crates/piperine-conformance/cases/library_1/`, `.specs/features/conformance/findings/library-1.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: library-1
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/library_1/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §22.2.1 to §22.2.9`

---


#### T31: Rules of §22.2.10 to §22.2.17

**What**: Fill the rows of §22.2.10 to §22.2.17 (about 60 items) in `library_1.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/library-1.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/library_1.tsv`
**Also touches**: `crates/piperine-conformance/cases/library_1/`, `.specs/features/conformance/findings/library-1.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: library-1
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/library_1/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §22.2.10 to §22.2.17`

---


#### T32: Rules of §22.3 to §22.5

**What**: Fill the rows of §22.3 to §22.5 (about 66 items) in `library_2.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/library-2.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/library_2.tsv`
**Also touches**: `crates/piperine-conformance/cases/library_2/`, `.specs/features/conformance/findings/library-2.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: library-2
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/library_2/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §22.3 to §22.5`

---


#### T33: Rules of §22.6 to §22.9

**What**: Fill the rows of §22.6 to §22.9 (about 50 items) in `library_2.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/library-2.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/library_2.tsv`
**Also touches**: `crates/piperine-conformance/cases/library_2/`, `.specs/features/conformance/findings/library-2.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: library-2
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/library_2/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §22.6 to §22.9`

---


#### T34: Rules of §22.11 to §23.3

**What**: Fill the rows of §22.11 to §23.3 (about 57 items) in `library_2.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/library-2.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/library_2.tsv`
**Also touches**: `crates/piperine-conformance/cases/library_2/`, `.specs/features/conformance/findings/library-2.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: library-2
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/library_2/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of §22.11 to §23.3`

---


#### T35: Rules of `index.md` and Appendix A

**What**: Fill the rows of `index.md` and Appendix A (about 88 items) in `appendices.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/appendices.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/appendices.tsv`
**Also touches**: `crates/piperine-conformance/cases/appendices/`, `.specs/features/conformance/findings/appendices.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: appendices
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/appendices/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of `index.md` and Appendix A`

---


#### T36: Rules of Appendix B

**What**: Fill the rows of Appendix B (about 56 items) in `appendices.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/appendices.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/appendices.tsv`
**Also touches**: `crates/piperine-conformance/cases/appendices/`, `.specs/features/conformance/findings/appendices.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: appendices
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/appendices/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of Appendix B`

---


#### T37: Rules of Appendix H

**What**: Fill the rows of Appendix H (about 75 items) in `appendices.tsv`: class, the proof of each side, and a case for each side that has none. Read each rule before looking for its test; cite a test only when its assertion is as strong as the rule. A disagreement goes to `findings/appendices.md`; the case is written as the rule says.

**Where**: `crates/piperine-conformance/ledger/appendices.tsv`
**Also touches**: `crates/piperine-conformance/cases/appendices/`, `.specs/features/conformance/findings/appendices.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4; CONF-15
**Lane**: appendices
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every row of the sections has a class and its proofs
- [ ] each refused case was tried with `piperine check` and holds one mistake
- [ ] run cases: one design per section

**Tests**: the cases of `cases/appendices/`, run by `cases::` of the target
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of Appendix H`

---


#### T38: Rules of Appendices C and G, and the notes of D to F

**What**: Fill the rows of C and G from `per_item.tsv` (cite its rows' tests) and the eight Resolution notes of D, E and F.

**Where**: `crates/piperine-conformance/ledger/appendices.tsv`
**Also touches**: `crates/piperine-conformance/cases/appendices/`, `.specs/features/conformance/findings/appendices.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4
**Lane**: appendices
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] no item of `per_item.tsv` has a second, different proof

**Tests**: the guard over the filled file (phase 3)
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the rules of appendices c to g`

---


#### T39: The 192 codes, checked against each other

**What**: Fill the `code` rows of every part, which T8 put in one file: cite the source of `code01_ac3` that raises each code at its place, and the gap for the codes a later feature owns. Confirm that a rule whose text names a code and the code's own row cite programs of the same condition.

**Where**: `crates/piperine-conformance/ledger/codes.tsv`
**Also touches**: `.specs/features/conformance/findings/appendices.md`
**Depends on**: T8
**Requirement**: CONF-14, AC 4
**Lane**: appendices
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] 192 rows; the only gaps are codes owned by `foreign-models` and `gradients`

**Tests**: the guard over the filled file (phase 3)
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the row of every error code`

---


#### T40: Gallery D: the rows the closure does not assert

**What**: One row per walkthrough row of Appendix D (about 104), cited to the closure's test, to a test here, or marked structure or explanation. Tests for the operating point, `dc`, `ac`, `noise` and time-point rows on the closure's own harness designs.

**Where**: `crates/piperine-conformance/tests/conformance/gallery_d.rs`
**Also touches**: `crates/piperine-conformance/ledger/gallery_d.tsv`
**Depends on**: T8
**Requirement**: CONF-12, AC 1, 2, 4
**Lane**: galleries
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every walkthrough row has a line
- [ ] each value is the row's own number or a closed form written beside the assertion

**Tests**: one test per section and analysis, named after the row
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the other rows of gallery d`

---


#### T41: Gallery E: the rows the closure does not assert

**What**: One row per walkthrough row of Appendix E (about 63), cited to the closure's test, to a test here, or marked structure or explanation. Tests for the operating point, `dc`, `ac`, `noise` and time-point rows on the closure's own harness designs.

**Where**: `crates/piperine-conformance/tests/conformance/gallery_e.rs`
**Also touches**: `crates/piperine-conformance/ledger/gallery_e.tsv`
**Depends on**: T8
**Requirement**: CONF-12, AC 1, 2, 4
**Lane**: galleries
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every walkthrough row has a line
- [ ] each value is the row's own number or a closed form written beside the assertion

**Tests**: one test per section and analysis, named after the row
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the other rows of gallery e`

---


#### T42: Gallery F: the rows the closure does not assert

**What**: One row per walkthrough row of Appendix F (about 110), cited to the closure's test, to a test here, or marked structure or explanation. Tests for the operating point, `dc`, `ac`, `noise` and time-point rows on the closure's own harness designs. `ShareCharge` with its switch closed at the start fails with `E0503` naming the holds and the switch; the `Dc` of F.2 fails naming its singular nodes.

**Where**: `crates/piperine-conformance/tests/conformance/gallery_f.rs`
**Also touches**: `crates/piperine-conformance/ledger/gallery_f.tsv`
**Depends on**: T8
**Requirement**: CONF-12, AC 1 to 4
**Lane**: galleries
**Executor**: **Opus implements** (delicate: singular starts and mixed operating points); another Opus verifies

**Done when**:
- [ ] every walkthrough row has a line
- [ ] each value is the row's own number or a closed form written beside the assertion

**Tests**: one test per section and analysis, named after the row
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the other rows of gallery f`

---


#### T43: Generated: placement and forbidden forms

**What**: The case tables of B.2.1 and B.3.6 as the design states: a program with a hole per position, the expectation read from the specification.

**Where**: `crates/piperine-conformance/tests/conformance/generated_grammar.rs`
**Also touches**: `crates/piperine-conformance/src/placement.rs`
**Depends on**: T8
**Requirement**: CONF-16, AC 1, 2, 4
**Lane**: generated
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] 24 positions, each construct class accepted or refused as its row says
- [ ] every row of B.3.6 refused with its code

**Tests**: the two generated tests, and a planted 25th row that must fail by name
**Gate**: lane (no cargo)

**Commit**: `test(conformance): placement and forbidden forms from the grammar`

---


#### T44: Generated: the method tables of Appendix H

**What**: Parse the signature column of the tables of Appendix H and make one accepted and one refused program per row and receiver type.

**Where**: `crates/piperine-conformance/tests/conformance/generated_library.rs`
**Also touches**: `crates/piperine-conformance/src/signatures.rs`
**Depends on**: T8
**Requirement**: CONF-16, AC 3, 4
**Lane**: generated
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every table row makes a case or fails by name
- [ ] cases are joined into few programs where all are accepted

**Tests**: the accepted and refused tests, and a planted signature the parser cannot read
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the library tables of appendix h`

---


#### T45: `ExpressionSet`: typed value expressions

**What**: The generator of the design: type first, legal by construction, seeded, each expression written in a `const` and in a reaction; reduction of a mismatch; the list of operators, conversions and methods a set must contain.

**Where**: `crates/piperine-conformance/src/expressions.rs`
**Also touches**: nothing else
**Depends on**: T8
**Requirement**: CONF-11, AC 1 to 4
**Lane**: generated
**Executor**: **Opus implements** (delicate: the generator must know the type rules, and what it cannot draw is never tested); another Opus verifies

**Done when**:
- [ ] integers of 1 to 256 bits, `bool`, `f32`, `f64`, structs, tuples, arrays, enums, `match`
- [ ] only the forms C.2.4 names are left out

**Tests**: unit: the same seed gives the same text; every required operator occurs; a planted difference is reduced to its smallest expression
**Gate**: lane (no cargo)

**Commit**: `feat(conformance): draw typed value expressions`

---


#### T46: Elaboration equals the run, over the whole value language

**What**: The test over eight designs of about 200 expressions with fixed seeds, and `CONFORMANCE_EXPRESSIONS=<n>` for more on request. `elaboration_equality.rs` stays.

**Where**: `crates/piperine-conformance/tests/conformance/expressions.rs`
**Also touches**: nothing else
**Depends on**: T45
**Requirement**: CONF-11, AC 1, 3; CONF-19, AC 3
**Lane**: generated
**Executor**: **Opus implements** (delicate: the second opinion of U9); another Opus verifies

**Done when**:
- [ ] eight designs, counted in the 200
- [ ] a failure prints the reduced expression, the operands and the seed

**Tests**: the eight designs compared byte for byte
**Gate**: lane (no cargo)

**Commit**: `test(conformance): elaboration equals the run`

---


#### T47: Verilog and MSL twins of the five digital designs

**What**: Write the pairs: `Counter` (§12.1), the flip-flop of E.1, the pipeline of E.3, the UART of E.4, the buck's `Dpwm` at a fixed duty. Each Verilog twin initialises every register and prints `net tick value` on each change; each header names the documented difference it keeps from showing.

**Where**: `crates/piperine-conformance/oracle/verilog/`
**Also touches**: nothing else
**Depends on**: T8
**Requirement**: CONF-05, AC 1
**Lane**: oracles
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] five pairs with the same net names and tick
- [ ] each `.v` was run once with the installed Verilator (no cargo needed) and gave a change list

**Tests**: `oracle_digital.rs` (T48)
**Gate**: lane (no cargo)

**Commit**: `test(conformance): verilog twins of five digital designs`

---


#### T48: Digital twins against their records

**What**: One test per twin over `ChangeList`. The first records are written from Verilator by hand in this lane with the design's header; T59 regenerates them through the test.

**Where**: `crates/piperine-conformance/tests/conformance/oracle_digital.rs`
**Also touches**: `crates/piperine-conformance/oracle/verilog/*.changes`
**Depends on**: T47
**Requirement**: CONF-05
**Lane**: oracles
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] no value of a record was written from Piperine's output

**Tests**: five tests, one per twin, and one with a planted late edge
**Gate**: lane (no cargo)

**Commit**: `test(conformance): digital twins against verilator`

---


#### T49: Mixed twins and the tri-state bus against XSPICE

**What**: Four decks and their MSL twins: comparator, flip-flop and `D2A` into an RC; the delta-sigma of D.5; a counter-driven converter into an RC; a bus with two tri-state drivers and a pull. Bridge delays of 1 ps, a fixed maximum step, the XSPICE states mapped to the levels of §6.

**Where**: `crates/piperine-conformance/tests/conformance/oracle_mixed.rs`
**Also touches**: `crates/piperine-conformance/oracle/xspice/`
**Depends on**: T8
**Requirement**: CONF-06
**Lane**: oracles
**Executor**: **Opus implements** (delicate: edge times, delays and strengths across two event engines); another Opus verifies

**Done when**:
- [ ] each deck was run once with ngspice
- [ ] the bound is `ttol`, one tick and the deck's own delays, never a measured number

**Tests**: four tests; a missing `digital.cm` fails by name
**Gate**: lane (no cargo)

**Commit**: `test(conformance): mixed twins against xspice`

---


#### T50: `ac` after a point that never settles; two thin margins

**What**: `ac` of a design whose operating point does not go quiet fails with `E0501` or `E0506` naming the net and gives no row. And the experiment that shows why `diode_iv` and `tran_rc` sit near their bound (one input changed at a time: step control, print interpolation, `gmin`), its result written in the header of their test.

**Where**: `crates/piperine-conformance/tests/conformance/unsettled.rs`
**Also touches**: the header of the parity test that holds the two twins (`baseline.md` names it), `.specs/features/conformance/findings/oracles.md`
**Depends on**: T8
**Requirement**: CONF-10; CONF-04
**Lane**: oracles
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] no tolerance and no solver setting changes
- [ ] the experiment is planned here and run in phase 3, which completes the header

**Tests**: `unsettled::ac_after_an_operating_point_that_never_settles_gives_no_row`
**Gate**: lane (no cargo)

**Commit**: `test(conformance): ac after a point that never settles`

---


#### T51: Kit: the library, its shapes and `create`

**What**: The checks of ABI §2, §3.3, §8.2, §10 and §11 of the design's table.

**Where**: `crates/piperine-abi-conformance/src/shape_checks.rs`
**Also touches**: nothing else
**Depends on**: T8
**Requirement**: CONF-17, AC 2, 6
**Lane**: abi-kit
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every check carries its section and a cause a stranger can act on

**Tests**: unit tests over Rust devices built with `piperine-abi`: one conforming, one broken per check
**Gate**: lane (no cargo)

**Commit**: `feat(abi-conformance): check a library's shapes`

---


#### T52: Kit: `evaluate`

**What**: The checks of ABI §8.1 and §8.4: operands by layout kind from a fixed seed, offsets 0 and 1, the bytes around each buffer, repeated and reordered calls, partials by `VerifyVerdict`, allowed statuses, "not exercised" when every point faults. The bound `1e-6` becomes a named constant of `piperine-abi`'s `verify`.

**Where**: `crates/piperine-abi-conformance/src/evaluate_checks.rs`
**Also touches**: `crates/piperine-abi-conformance/src/operands.rs`, `crates/piperine-abi/src/verify.rs`
**Depends on**: T51
**Requirement**: CONF-17, AC 1, 2, 6
**Lane**: abi-kit
**Executor**: **Opus implements** (delicate: calls on foreign code with unaligned and guarded buffers); another Opus verifies

**Done when**:
- [ ] no `unsafe` in the kit
- [ ] no operand outside a parameter's declared bounds

**Tests**: unit: an impure device, one that aligns its reads, one that writes past its buffer inside a larger one, a wrong partial, a forbidden `RESHAPE`
**Gate**: lane (no cargo)

**Commit**: `feat(abi-conformance): check a library's functions`

---


#### T53: Kit: `react`, `destroy` and threads

**What**: The checks of ABI §8.3, §8.5, §8.6 and §12.2: equal reads give equal commits, commits inside their sites, many instances created and destroyed, two instances on two threads against a serial run. The report's last lines list the sections a kit cannot see.

**Where**: `crates/piperine-abi-conformance/src/reaction_checks.rs`
**Also touches**: nothing else
**Depends on**: T52
**Requirement**: CONF-17, AC 5, 6
**Lane**: abi-kit
**Executor**: **Opus implements** (delicate: concurrency and commit rules); another Opus verifies

**Done when**:
- [ ] an `IRREVERSIBLE` reaction is called once and said so

**Tests**: unit: a reaction with memory, a commit outside its site, a device with a global counter
**Gate**: lane (no cargo)

**Commit**: `feat(abi-conformance): check a library's reactions and threads`

---


#### T54: The ABI's own ledger

**What**: A row for each numbered paragraph, the six sections of chapter 8 and V1 to V9 (70 with §11.5 of `main`; T1 has the count): whom it binds, the kit check or the solver's test, and the broken fixture. Its inventory reads `docs/abi/` by its own forms.

**Where**: `crates/piperine-conformance/ledger/abi.tsv`
**Also touches**: `crates/piperine-conformance/src/abi_inventory.rs`, `crates/piperine-conformance/tests/conformance/abi_ledger.rs`
**Depends on**: T53
**Requirement**: CONF-18, AC 1
**Lane**: abi-kit
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] a row for each item of T1's count
- [ ] each caller row cites a test of a solver or of `piperine-abi`

**Tests**: the guard over `abi.tsv`, and a planted paragraph with no row
**Gate**: lane (no cargo)

**Commit**: `test(conformance): the ledger of the device abi`

---


#### T55: A device in C, and ten ways to break it

**What**: One C source of a small mixed device (a resistor with a comparator reaction) written from `docs/abi/` alone, without the Rust crate, and ten preprocessor switches that each break one section: no symbol, small size, newer minor, V-rule, null entry, parameter lost by `create`, impure function, wrong partial, alignment assumed or bytes past a buffer, commit outside its site. The helper that compiles it with `cc` once per process.

**Where**: `crates/piperine-abi-conformance/tests/conformance/c_device.rs`
**Also touches**: `crates/piperine-abi-conformance/fixtures/device.c`
**Depends on**: T8
**Requirement**: CONF-17, AC 7; CONF-18, AC 2
**Lane**: abi-cli
**Executor**: **Opus implements** (delicate: the layouts are written by hand from the text; a gap in the text shows here); another Opus verifies

**Done when**:
- [ ] `cc -Wall -Wextra -Werror` accepts the ten variants and the good one (run in the lane)
- [ ] any layout the text does not fix is a finding

**Tests**: eleven tests: the good device conforms, each variant fails its section and no other
**Gate**: lane (no cargo)

**Commit**: `test(abi-conformance): a device in c and ten broken ones`

---


#### T56: `piperine abi-check <library>`

**What**: The command: load by path, print the section before the calls and the outcome after, summary, exit codes 0 and 1. The fixtures of `piperine-mcu-fixtures` give the loader's refusals; a library the transpiler built from `std` gives the good Rust case.

**Where**: `crates/piperine-cli/src/commands/abi_check.rs`
**Also touches**: `crates/piperine-cli/src/{cli,commands}.rs`, `crates/piperine-cli/tests/commands/abi_check.rs`
**Depends on**: T8
**Requirement**: CONF-17, AC 1 to 4, 7
**Lane**: abi-cli
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] each line is flushed before the library is called
- [ ] help text names the exit codes

**Tests**: child-process tests: conforming (std), broken, absent file, text file, no entry; the order of the lines
**Gate**: lane (no cargo)

**Commit**: `feat(cli): check a device library against the abi`

---


### Phase 3: Review, merge and build (one lane)


#### T57: A proof read by a second pair of eyes

**What**: Before the merge, an Opus reviewer who wrote none of the lanes reads, for each rule lane: every `definition` row, every `value` row whose proof is a cited test, and one row in ten of the rest, against the rule's text. Rows it refuses go back to the lane's owner, still without cargo.

**Where**: `.specs/features/conformance/findings/review.md`
**Also touches**: nothing else
**Depends on**: T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25, T26, T27, T28, T29, T30, T31, T32, T33, T34, T35, T36, T37, T38, T39, T40, T41, T42, T43, T44, T45, T46, T47, T48, T49, T50, T51, T52, T53, T54, T55, T56
**Requirement**: CONF-14, AC 4
**Lane**: merge
**Executor**: **Opus implements** (delicate: judges the rows, not the code); another Opus verifies

**Done when**:
- [ ] every rule lane has its section with the rows read and those refused
- [ ] no refused row is left as it was

**Tests**: no new test; the review is the evidence `findings/review.md` holds
**Gate**: phase

**Commit**: `docs(specs): review the rows of the ledgers`

---


#### T58: Merge the lanes and build

**What**: Merge the 14 lanes, mark the ledgers filled, build once, run the kit, the CLI and the conformance target; send each wrong case back to its lane's owner as a fix round.

**Where**: `crates/piperine-conformance/tests/conformance/main.rs`
**Also touches**: whatever a merge needs; no lane file by hand
**Depends on**: T57
**Requirement**: CONF-14, CONF-15
**Lane**: merge
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] zero warnings
- [ ] every failure is either fixed as a wrong case or an entry of `findings/`

**Tests**: all targets of the feature run; the list of failures is complete
**Gate**: phase

**Commit**: `test(conformance): join the lanes`

---


#### T59: Records regenerated, run cases settled

**What**: Regenerate the five Verilator records through the test and compare with the lane's; run every run case and expression design cold; finish the experiment of T50 and its header; count the designs.

**Where**: `crates/piperine-conformance/oracle/verilog/`
**Also touches**: the header T50 names
**Depends on**: T58
**Requirement**: CONF-05, AC 3; CONF-04; CONF-19, AC 2
**Lane**: merge
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the regenerated records are byte-equal to the committed ones, or the difference is explained and committed
- [ ] at most 200 designs

**Tests**: `Run conformance`, cold and warm
**Gate**: phase

**Commit**: `test(conformance): settle the records and the run cases`

---


#### T60: Findings sorted

**What**: Join the lanes' findings and the failures of T58 and T59 into one list, each a wrong case, a defect with its crate, a form a later feature owns, or a contradiction in the specification with a proposal for the user. Split T61 to T63 into more tasks when one would hold more than about 15 defects.

**Where**: `.specs/features/conformance/findings/sorted.md`
**Also touches**: `GAPS.md` (rows of forms later features own)
**Depends on**: T59
**Requirement**: CONF-20, AC 1
**Lane**: merge
**Executor**: **Opus implements** (delicate: decides what is a defect and what is a misread rule); another Opus verifies

**Done when**:
- [ ] no failure of the build without an entry
- [ ] contradictions of the specification reported to the user before phase 4 ends

**Tests**: the failing tests of T58 and T59, each named by an entry
**Gate**: phase

**Commit**: `docs(specs): sort the findings of conformance`

---


### Phase 4: Defects (after the build, at most three lanes)


#### T61: Defects: language front end

**What**: Fix the defects T60 gave to `msl/`, `pom/` and `types/`. The failing case is the test; the rule is the reference; one commit per defect.

**Where**: `crates/piperine-language/src/`
**Also touches**: the files each defect names in `sorted.md`
**Depends on**: T60
**Requirement**: CONF-20, AC 2
**Lane**: defects-language
**Executor**: **Opus implements** (delicate: compiler and engine behaviour); another Opus verifies

**Done when**:
- [ ] each case green with no change to it
- [ ] no assertion of an existing test weakened

**Tests**: the cases that found them, and the touched crate's targets
**Gate**: phase

**Commit**: `fix(language): obey the rules conformance found broken`

---


#### T62: Defects: elaboration, transpiler and engines

**What**: Fix the defects T60 gave to elaboration, `piperine-plan`, `piperine-transpile` and the solvers. The failing case is the test; the rule is the reference; one commit per defect.

**Where**: `crates/piperine-language/src/elaboration/`
**Also touches**: the files each defect names in `sorted.md`
**Depends on**: T60
**Requirement**: CONF-20, AC 2
**Lane**: defects-elaboration
**Executor**: **Opus implements** (delicate: compiler and engine behaviour); another Opus verifies

**Done when**:
- [ ] each case green with no change to it
- [ ] no assertion of an existing test weakened

**Tests**: the cases that found them, and the touched crate's targets
**Gate**: phase

**Commit**: `fix(elaboration): obey the rules conformance found broken`

---


#### T63: Defects: library and host

**What**: Fix the defects T60 gave to `std`, `piperine-api` and `piperine-cli`. The failing case is the test; the rule is the reference; one commit per defect.

**Where**: `crates/piperine-language/std/`
**Also touches**: the files each defect names in `sorted.md`
**Depends on**: T60
**Requirement**: CONF-20, AC 2
**Lane**: defects-library
**Executor**: **Opus implements** (delicate: compiler and engine behaviour); another Opus verifies

**Done when**:
- [ ] each case green with no change to it
- [ ] no assertion of an existing test weakened

**Tests**: the cases that found them, and the touched crate's targets
**Gate**: phase

**Commit**: `fix(library): obey the rules conformance found broken`

---


### Phase 5: Documents


#### T64: The Book and the ABI pages

**What**: A short part of the Book on checking a device library, with the command and its real output; a section of chapter 10 of `docs/abi/` on what the kit checks and cannot see. Ends with the artifacts published and the user's Book review.

**Where**: `docs/book/content.html`
**Also touches**: `docs/abi/part_iv_conformance.md`, `tests/book/`, `tests/book/inventory.tsv`
**Depends on**: T61, T62, T63
**Requirement**: CONF-13, AC 2
**Lane**: documents
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every listing has a row and a test
- [ ] the user reviewed the Book part

**Tests**: the listing tests of the Book
**Gate**: phase

**Commit**: `docs(book): checking a device library`

---


#### T65: Appendix C.2, `GAPS.md` and `ROADMAP.md`

**What**: Appendix C.2: the second opinion of each area. `GAPS.md`: U2, U4 and U9 closed, §9 from the ledger's numbers. `ROADMAP.md`: the feature delivered. A reworded rule gets its new fingerprint in the same commit.

**Where**: `GAPS.md`
**Also touches**: `ROADMAP.md`, `docs/spec/appendix_c_implementation.md`, `crates/piperine-conformance/ledger/appendices.tsv`
**Depends on**: T61, T62, T63
**Requirement**: CONF-13, AC 1; CONF-11, AC 5; CONF-14, AC 5
**Lane**: documents
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] no number of §9 is written by hand: a test compares it with the ledger

**Tests**: `ledger::gaps_shares_equal_the_ledger`
**Gate**: phase

**Commit**: `docs(gaps): close u2, u4 and u9`

---


### Phase 6: Verification and close


#### T66: Break it and see

**What**: A fresh Opus takes at least five rows per lane (at least two of class `value`), breaks the behaviour each names in a scratch worktree, and requires the cited proof to fail; and tries, per lane, two programs nobody wrote. What survives becomes a stronger case.

**Where**: `.specs/features/conformance/verification.md`
**Also touches**: `crates/piperine-conformance/cases/`
**Depends on**: T64, T65
**Requirement**: CONF-14, AC 6
**Lane**: verify
**Executor**: **Opus implements** (delicate: the end review); another Opus verifies

**Done when**:
- [ ] 70 rows or more, each with what was broken and which test failed
- [ ] no surviving break is left

**Tests**: the strengthened cases
**Gate**: phase

**Commit**: `docs(specs): verify conformance`

---


#### T67: Measure, the full gate, close

**What**: Measure the conformance target cold and warm (wall, CPU, peak memory, cache) and replace the estimates of the spec; then the full gate, once.

**Where**: `.specs/features/conformance/proofs.md`
**Also touches**: `.specs/features/conformance/{spec,verification}.md`, `.specs/STATE.md`
**Depends on**: T66
**Requirement**: CONF-19, AC 1; CONF-20, AC 2
**Lane**: verify
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the measured table is in `verification.md`
- [ ] no open finding without an owner feature
- [ ] `validate_verification.py conformance` exits 0

**Tests**: the full gate
**Gate**: full

**Commit**: `docs(specs): close conformance`

---


## Checks

One claim per criterion. A proof `run <name>` reads one line of the output of the `Run <name>` line of the header; a proof in backticks is a command that exits 0. The test names are the ones the tasks must use.


**C1** - Every item of the specification has a ledger row. (CONF-14, AC 1)
Proof: run conformance | test ledger::every_item_of_the_specification_has_a_row ... ok

**C2** - A reworded rule makes its row stale, and reflowed lines do not. (CONF-14, AC 2)
Proof: run lib | test ledger::tests::a_reworded_rule_is_reported_with_its_new_fingerprint ... ok

**C3** - A row citing a test or a case that does not exist is refused. (CONF-14, AC 3)
Proof: run lib | test ledger::tests::a_dangling_proof_is_reported ... ok

**C4** - A side with no proof and no owned gap is refused. (CONF-14, AC 4)
Proof: run lib | test ledger::tests::a_side_without_proof_needs_a_gap_with_an_owner ... ok

**C5** - Every row of the workspace is filled, fresh and backed by proofs that exist. (CONF-14, AC 2 to 4)
Proof: run conformance | test ledger::every_row_is_fresh_and_proven ... ok

**C6** - The shares of `GAPS.md` §9 are the ledger's. (CONF-14, AC 5; CONF-13, AC 1)
Proof: run conformance | test ledger::gaps_shares_equal_the_ledger ... ok

**C7** - The verification broke at least five rows per lane and each proof failed. (CONF-14, AC 6)
Proof: `test $(grep -c '^| broken |' .specs/features/conformance/verification.md) -ge 70`

**C8** - An accepted case gives no diagnostic; a planted diagnostic breaks it. (CONF-15, AC 1)
Proof: run lib | test case_runner::tests::an_accepted_case_with_a_diagnostic_is_broken ... ok

**C9** - A refused case gives exactly its diagnostics, by code, line and column. (CONF-15, AC 2)
Proof: run lib | test case_runner::tests::a_refusal_elsewhere_or_with_another_code_is_broken ... ok

**C10** - A run case must write exactly the checks it lists, each passing. (CONF-15, AC 3)
Proof: run conformance | test cases::a_check_that_did_not_run_breaks_the_case ... ok

**C11** - A case file with no header or cited by no row is refused. (CONF-15, AC 4)
Proof: run conformance | test ledger::every_case_file_is_cited ... ok

**C12** - The cases of the lane values-1 hold. (CONF-15, AC 1 to 3)
Proof: run conformance | test cases::values_1_hold ... ok

**C13** - The cases of the lane values-2 hold. (CONF-15, AC 1 to 3)
Proof: run conformance | test cases::values_2_hold ... ok

**C14** - The cases of the lane carriers hold. (CONF-15, AC 1 to 3)
Proof: run conformance | test cases::carriers_hold ... ok

**C15** - The cases of the lane structure hold. (CONF-15, AC 1 to 3)
Proof: run conformance | test cases::structure_hold ... ok

**C16** - The cases of the lane behavior hold. (CONF-15, AC 1 to 3)
Proof: run conformance | test cases::behavior_hold ... ok

**C17** - The cases of the lane execution hold. (CONF-15, AC 1 to 3)
Proof: run conformance | test cases::execution_hold ... ok

**C18** - The cases of the lane library-1 hold. (CONF-15, AC 1 to 3)
Proof: run conformance | test cases::library_1_hold ... ok

**C19** - The cases of the lane library-2 hold. (CONF-15, AC 1 to 3)
Proof: run conformance | test cases::library_2_hold ... ok

**C20** - The cases of the lane appendices hold. (CONF-15, AC 1 to 3)
Proof: run conformance | test cases::appendices_hold ... ok

**C21** - Each position of B.2.1 accepts and refuses as its row says. (CONF-16, AC 1)
Proof: run conformance | test generated_grammar::every_position_admits_what_its_row_admits ... ok

**C22** - Each form of B.3.6 is refused with its code. (CONF-16, AC 2)
Proof: run conformance | test generated_grammar::every_forbidden_form_is_refused_with_its_code ... ok

**C23** - Each method of Appendix H has its signature. (CONF-16, AC 3)
Proof: run conformance | test generated_library::every_method_has_the_signature_of_its_row ... ok

**C24** - A table row no case can be made of fails by name. (CONF-16, AC 4)
Proof: run conformance | test generated_grammar::a_row_with_no_case_fails_by_name ... ok

**C25** - The counter equals its Verilator record, tick and bit. (CONF-05, AC 1)
Proof: run conformance | test oracle_digital::counter_equals_its_record ... ok

**C26** - The flip-flop equals its Verilator record, tick and bit. (CONF-05, AC 1)
Proof: run conformance | test oracle_digital::flip_flop_equals_its_record ... ok

**C27** - The pipeline equals its Verilator record, tick and bit. (CONF-05, AC 1)
Proof: run conformance | test oracle_digital::pipeline_equals_its_record ... ok

**C28** - The UART equals its Verilator record, tick and bit. (CONF-05, AC 1)
Proof: run conformance | test oracle_digital::uart_equals_its_record ... ok

**C29** - The `Dpwm` equals its Verilator record, tick and bit. (CONF-05, AC 1)
Proof: run conformance | test oracle_digital::dpwm_equals_its_record ... ok

**C30** - A record whose twin changed is refused, naming the command. (CONF-05, AC 2)
Proof: run lib | test change_list::tests::a_record_of_another_twin_is_refused ... ok

**C31** - Regenerated records are byte-equal. (CONF-05, AC 3)
Proof: `PIPERINE_RECORD_VERILATOR=1 cargo test -p piperine-conformance --test conformance oracle_digital:: && git diff --exit-code -- crates/piperine-conformance/oracle/verilog`

**C32** - A missing Verilator fails the recording only. (CONF-05, AC 4)
Proof: run lib | test change_list::tests::recording_without_the_tool_fails_naming_it ... ok

**C33** - A difference names the net, the tick and both values. (CONF-05, AC 5)
Proof: run lib | test change_list::tests::the_first_difference_is_named ... ok

**C34** - The comparator, flip-flop and converter agrees with XSPICE, waveform and edges. (CONF-06, AC 1, 2)
Proof: run conformance | test oracle_mixed::comparator_chain_agrees_with_xspice ... ok

**C35** - The delta-sigma modulator agrees with XSPICE, waveform and edges. (CONF-06, AC 1, 2)
Proof: run conformance | test oracle_mixed::delta_sigma_agrees_with_xspice ... ok

**C36** - The counter-driven converter agrees with XSPICE, waveform and edges. (CONF-06, AC 1, 2)
Proof: run conformance | test oracle_mixed::counter_converter_agrees_with_xspice ... ok

**C37** - The tri-state bus resolves as XSPICE does, X and Z included. (CONF-06, AC 3)
Proof: run conformance | test oracle_mixed::tri_state_bus_agrees_with_xspice ... ok

**C38** - Missing digital code models fail by name. (CONF-06, AC 4)
Proof: run conformance | test oracle_mixed::missing_code_models_fail_by_name ... ok

**C39** - Elaboration and the run give the same bytes over the drawn expressions. (CONF-11, AC 1)
Proof: run conformance | test expressions::elaboration_equals_the_run ... ok

**C40** - Every operator, conversion and method occurs in the set. (CONF-11, AC 2)
Proof: run lib | test expressions::tests::every_operator_conversion_and_method_is_drawn ... ok

**C41** - A difference is reduced to its smallest expression. (CONF-11, AC 3)
Proof: run lib | test expressions::tests::a_difference_is_reduced ... ok

**C42** - Only the forms of C.2.4 are left out. (CONF-11, AC 4)
Proof: run lib | test expressions::tests::only_the_forms_of_c_2_4_are_left_out ... ok

**C43** - Appendix C.2 names the second opinion of each area. (CONF-11, AC 5)
Proof: run conformance | test ledger::appendix_c_names_the_second_opinion_of_each_area ... ok

**C44** - `ac` after a point that never settles fails and gives no row. (CONF-10, AC 1)
Proof: run conformance | test unsettled::ac_after_an_operating_point_that_never_settles_gives_no_row ... ok

**C45** - A conforming library passes with exit 0. (CONF-17, AC 1, 7)
Proof: run cli | test abi_check::a_library_built_from_the_standard_library_keeps_the_abi ... ok

**C46** - A broken library prints its section and exits 1. (CONF-17, AC 2)
Proof: run cli | test abi_check::a_broken_section_is_named_with_its_cause ... ok

**C47** - The section is printed before the library is called. (CONF-17, AC 3)
Proof: run cli | test abi_check::a_library_that_ends_the_process_is_named_by_the_last_line ... ok

**C48** - A file that is no library is refused with its cause. (CONF-17, AC 4)
Proof: run cli | test abi_check::a_file_that_is_no_device_library_is_refused_with_its_cause ... ok

**C49** - Two instances on two threads equal a serial run. (CONF-17, AC 5)
Proof: run kit | test reaction_checks::tests::a_device_with_a_global_counter_is_reported ... ok

**C50** - A function that always faults is "not exercised". (CONF-17, AC 6)
Proof: run kit | test frame_rules::tests::a_function_that_always_faults_is_not_said_to_pass ... ok

**C51** - The device written in C conforms. (CONF-17, AC 7)
Proof: run kit | test c_device::a_device_in_c_keeps_the_abi ... ok

**C52** - Every paragraph of the ABI has a row. (CONF-18, AC 1)
Proof: run conformance | test abi_ledger::every_paragraph_of_the_abi_is_accounted_for ... ok

**C53** - Each broken fixture fails its own section and no other. (CONF-18, AC 2)
Proof: run kit | test c_device::a_null_entry_fails ... ok
Proof: run kit | test c_device::a_constant_left_at_zero_fails_the_default_shape ... ok
Proof: run kit | test c_device::a_shape_broken_while_an_instance_uses_it_fails ... ok
Proof: run kit | test c_device::a_null_instance_answered_with_ok_fails ... ok
Proof: run kit | test c_device::a_pointer_kept_into_the_values_of_create_fails ... ok
Proof: run kit | test c_device::a_message_that_is_no_text_fails ... ok
Proof: run kit | test c_device::a_length_past_the_text_fails ... ok
Proof: run kit | test c_device::a_message_left_with_ok_fails ... ok
Proof: run kit | test c_device::a_message_create_leaves_with_ok_fails ... ok
Proof: run kit | test c_device::a_parameter_lost_by_create_fails ... ok
Proof: run kit | test c_device::a_function_that_keeps_another_call_fails ... ok
Proof: run kit | test c_device::a_wrong_partial_fails ... ok
Proof: run kit | test c_device::a_byte_changed_past_a_write_buffer_fails ... ok
Proof: run kit | test c_device::a_commit_outside_its_site_fails ... ok

**C54** - Every walkthrough row has a line and a proof or a mark. (CONF-12, AC 1)
Proof: run conformance | test ledger::every_walkthrough_row_is_accounted_for ... ok

**C55** - The analyses of gallery D give the values of their rows. (CONF-12, AC 2)
Proof: run conformance | test gallery_d::the_operating_points_and_sweeps_of_gallery_d ... ok

**C56** - The analyses of gallery E give the values of their rows. (CONF-12, AC 2)
Proof: run conformance | test gallery_e::the_operating_points_and_sweeps_of_gallery_e ... ok

**C57** - The analyses of gallery F give the values of their rows. (CONF-12, AC 2, 4)
Proof: run conformance | test gallery_f::converter_operating_point_holds_the_first_trial_at_half_the_reference ... ok
Proof: run conformance | test gallery_f::converter_dc_sweep_solves_each_point_and_runs_its_reactions ... ok
Proof: run conformance | test gallery_f::converter_no_small_signal_passes_the_held_sample ... ok
Proof: run conformance | test gallery_f::converter_and_array_have_no_noise ... ok
Proof: run conformance | test gallery_f::loop_every_analysis_without_holds_is_singular_at_the_filter ... ok
Proof: run conformance | test gallery_f::loop_small_signal_at_a_transients_last_instant_has_a_solution ... ok
Proof: run conformance | test gallery_f::array_operating_point_with_the_switches_on_and_off ... ok
Proof: run conformance | test gallery_f::array_dc_sweep_solves_through_the_open_switch ... ok
Proof: run conformance | test gallery_f::array_small_signal_of_a_cell_is_that_of_its_word_line ... ok

**C58** - `ShareCharge` started closed fails with `E0503`. (CONF-12, AC 3)
Proof: run conformance | test gallery_f::switch_closed_at_the_start_closes_a_loop_with_the_holds ... ok

**C59** - The two thin margins have their cause on record. (CONF-04, AC 1)
Proof: `grep -rq 'Cause of the thin margin of `diode_iv`' crates/piperine-parity/tests && grep -rq 'Cause of the thin margin of `tran_rc`' crates/piperine-parity/tests`

**C60** - The verification gives the measured cost. (CONF-19, AC 1)
Proof: `grep -q '^## Measured cost' .specs/features/conformance/verification.md`

**C61** - More than 200 compiled designs is refused, and none is compiled outside the count. (CONF-19, AC 2)
Proof: run lib | test suite_designs::tests::the_design_after_the_last_allowed_is_refused_with_the_count ... ok
Proof: run conformance | test cases::the_suite_compiles_at_most_200_designs ... ok

**C62** - More expressions are drawn only when asked for by name. (CONF-19, AC 3)
Proof: run lib | test expressions::tests::the_default_set_is_eight_designs ... ok

**C63** - Every finding has its rule, program and two behaviours, and none is open without an owner. (CONF-20, AC 1, 2)
Proof: run conformance | test ledger::every_finding_is_closed_or_owned ... ok

**C64** - The Book shows the command and its real output. (CONF-13, AC 2)
Proof: run cli-book | test abi_check_prints_a_verdict_per_section ... ok


---

## Handoff

**Dispatched:** nothing yet.
**Next step:** the user answers Questions A to D of `spec.md` and approves its refinement and this breakdown; then T1, on the `main` that holds all of `spec-closure`.
**Note:** the `**Approved**` line of `spec.md` is of 2026-11-18, for the earlier text. It does not approve the refinement, and `validate_tasks.py --execute` would not notice.
**Book review:** pending (T64).
