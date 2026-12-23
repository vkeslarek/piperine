# MCU co-simulation (`mcu-cosim`) Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/mcu-cosim/design.md`
**Spec**: `.specs/features/mcu-cosim/spec.md`
**Status**: Approved
**Approved**: 2026-12-21 - user: "Ok, o MCU cosim pode quebrar em tasks e colocar para desenvolver" (relayed by the coordinator, with the approval of the feature and of every recommendation of D1 to D9)
**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run ir-model**: `cargo test -p piperine-ir --test model external_body`
**Run lang-pom**: `cargo test -p piperine-language --test pom extern_abi`
**Run lang-types-modules**: `cargo test -p piperine-language --test types_modules extern_cosim`
**Run lang-refusals**: `cargo test -p piperine-language --test refusals extern`
**Run lang-elab-structure**: `cargo test -p piperine-language --test elab_structure extern_cosim`
**Run lang-std**: `cargo test -p piperine-language --test std mcu`
**Run plan-shape**: `cargo test -p piperine-plan --test shape interface`
**Run plan-circuit**: `cargo test -p piperine-plan --test circuit external`
**Run transpile-compile**: `cargo test -p piperine-transpile --test compile -- external descriptor_check`
**Run abi-contract**: `cargo test -p piperine-abi --test contract`
**Run mcu**: `cargo test -p piperine-mcu`
**Run mcu-nostd**: `cargo build -p piperine-mcu --no-default-features 2>&1`
**Run api-cosim**: `cargo test -p piperine-api --test session cosim`
**Run api-mcu**: `cargo test -p piperine-api --test session generic_mcu`
**Run api-records**: `cargo test -p piperine-api --test records extern_records`
**Run cli-commands**: `cargo test -p piperine-cli --test commands cosim`
**Run integrated**: `cargo test -p piperine --test integrated mcu_cosim`
**Run guards-boundaries**: `cargo test -p piperine-repository-guards --test boundaries`

**53 tasks in ten phases**: 41 implementation tasks, 8 phase verifications (T7, T12, T21, T26, T33, T39, T44, T49),
the documents of record reviewed (T50), the feature Verifier (T51), the one merge task (T52) and the full gate (T53).
The worktree is `~/Git/piperine-mcu`, branch `feature/mcu-cosim`, planned at `38cd945aa` (branched from
`origin/sc-5-5e`). The Example and the Book are out of scope (user, 2026-12-21: "Não precisa fazer o exemplo.").

**Executors (user rule).** Each task names its executor. **Opus** implements the thread and lockstep core, the
loading, the descriptor check and the subtle work (the `E0374` bundle rule, the lowering, `std::mcu` under risk R5,
the fixture build, the merge); **Sonnet** implements the mechanical work. **Opus verifies**: every phase ends with a
verification task run by an Opus agent that wrote none of the phase's tasks (the author never verifies their own
work). Its findings are fixed by the phase's executor in rounds one to three and by Opus from the fourth, never by
the verifier. A phase whose verification has an open finding does not close.

**Merge (design R8).** No rebase is planned. `feature/mcu-cosim` merges into `main` after `spec-closure` phase 5 has
closed and merged, through the one merge task at the end (T52); its conflicts with spec-closure's `types/` and
`elaboration/` are resolved there. The full gate (T53) then runs once, on the merged tree.

**Lanes.** At most three heavy lanes run at once. Each lane has its own worktree off `feature/mcu-cosim`, its own
`CARGO_TARGET_DIR`, `TMPDIR` and `PIPERINE_CACHE_DIR`, and merges back into `feature/mcu-cosim` when its phase's
verification closes. A task starts when every task of its `Depends on` is committed on its lane's branch or merged in
from the lane that owns it.

| Wave | Lanes at once (≤ 3 heavy) | Starts when |
| --- | --- | --- |
| 1 | **A**: phase 1 (language, IR) · **C**: phase 2 (ABI, fixture devices) · **B**: phase 3 (`piperine-mcu` runtime) | now |
| 2 | **B**: phase 4 (`McuDevice`) · **A1**: phase 5 plan tasks T27 to T29 · **A2**: phase 5 transpile tasks T30 to T32 | phase 4: phases 2 and 3 closed; phase 5: phases 1 and 2 closed |
| 3 | **A**: phase 6 (Session, records, texts) · **B**: phase 7's T40 (firmware fixtures) | phase 6: phase 5 closed; T40: phase 4 closed |
| 4 | **A**: phase 7, T41 to T43 | phase 6 closed and T40 committed |
| 5 | phase 8: **A**: T45 (api) · **B**: T46 (root integrated) · **C**: T47 and T48 (cli, guards) | phase 7 closed |
| 6 | one lane: phases 9 and 10 | phase 8 closed; T52 also waits for spec-closure phase 5 |

**File-overlap risks between lanes.**

| Shared file | Lanes | How it is reconciled |
| --- | --- | --- |
| root `Cargo.toml` (`members`, `default-members`), `Cargo.lock` | C (T11 adds `piperine-mcu-fixtures`), B (T13 adds `piperine-mcu`, `embedded-hal`) | wave 1: T13 commits first and lane C merges it before T11 commits; `Cargo.lock` is regenerated by the merger's build, never hand-merged |
| `crates/piperine-repository-guards/tests/boundaries/workspace_shape.rs` (`DEFAULT_MEMBERS`, `KEPT_CRATES`), `dependency_graph.rs` (`DOCUMENTED_ARROWS`), `data/target_plan.tsv`, `CLAUDE.md` and `ARCHITECTURE.md` crate tables | C (T11), B (T13), C (T48) | rows only, each crate's own row; the merger reconciles them row by row |
| `crates/piperine-abi/src/raw/` | C (T8, T9) writes; B (T22, T25) reads | phase 4 starts after phase 2 has merged into `feature/mcu-cosim` |
| `docs/spec/part_iii_structure.md`, `crates/piperine-language/tests/support/code_owners.tsv` | A only (T6, then T37) | sequential in lane A |
| `crates/piperine-mcu-fixtures/` | C (T11), then B (T40) | T40 starts after phase 2 has merged |
| `crates/piperine-api/tests/session/main.rs` | A (T34, T41, T42, T45) | sequential: phases 6, 7 and 8 in order |
| `crates/piperine-language/src/types/`, `elaboration/` | A (T3, T5) against `spec-closure` phase 5 on its own branch | T52, the merge task (R8) |

Rules every task follows (repeated so a worker needs no other file):

- **Environment.** Before any cargo command, in the same command: `CARGO_TARGET_DIR=/var/tmp/piperine-target-mcu-<lane> TMPDIR=/var/tmp/piperine-tmp-mcu-<lane> PIPERINE_CACHE_DIR=/var/tmp/piperine-cache-mcu-<lane> CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, and run it under `nice`. A heavy run (`cargo test --workspace`, a first open of a large design) goes inside `systemd-run --user --scope --quiet -p MemoryMax=14G -p MemorySwapMax=0 -p CPUQuota=300%`. If `df /home` or `df /var/tmp` passes 90 %, stop and report.
- Never `git stash`, never `git reset --hard`, never `git checkout -- .`, never a forced push, never `cargo clean`. Stop only a process the task started, by its own PID; **never kill a parent PID**.
- **Gate policy (CLAUDE.md).** Per task: the `**Build**` line, the task's `Gate`, and `cargo test -p <crate>` of each crate it touched. A task that touches `piperine-repository-guards` runs every target of that crate. The full gate runs once, in T53. No other feature's proofs are run.
- **No new test target**, with one exception: the new crate `piperine-mcu` gets one target, `tests/device/`, and its row `piperine-mcu 1` in `data/target_plan.tsv` (a new crate's row raises no existing cap). Every other test is a module of an existing target, in the crate it exercises; a file named in **Where** under `tests/` is a module of that target's `main.rs`.
- **Test names** are the ones `## Checks` prints: a check passes when its line, `<test name> ... ok`, appears in the run.
- **The spec stays with the code.** Each spec or ABI text task lands in the phase whose code makes the text true; it keeps the **PARA REVISÃO** mark of design §6.1 until T50. `GAPS.md` changes in the phase that makes `"cosim"` run (T38).
- **No tolerance moves.** `ToleranceContract` is not edited.
- **Code rules** (CLAUDE.md): no free function, no macro, full words, a `///` on every item, no `#[allow]`, no `unwrap` on a user path, `unsafe` only where the design puts it (`load/external.rs` beside `load.rs`; `piperine-abi`'s own three files); the POM mirrors the source.
- One atomic commit per task with the header given, checked first by `python3 ~/.claude/skills/tlc-spec-driven/scripts/check_commit.py --message "<msg>"` (a `WARN` is a fail), ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

### Planning decisions

1. **One fixture library per firmware** (design §8 leaves it open: a package has one `lib`, and one `cdylib` exports
   one `piperine_abi_1`). Each test library of `piperine-mcu-fixtures` is an `[[example]]` with
   `crate-type = ["cdylib"]`; `McuFixtureLibrary::path(name)` (the crate's `rlib`) builds it once per test process
   with `cargo build -p piperine-mcu-fixtures --example <name> --offline --target-dir <CARGO_TARGET_DIR>/mcu-fixtures`
   and returns the file. The `panic = "abort"` library (FAIL-03) is built the same way with
   `RUSTFLAGS="-C panic=abort"` into its own target directory.
2. **The test crates reach the fixtures as files.** `piperine-transpile`, `piperine-api`, `piperine-cli` and the root
   package take `piperine-mcu-fixtures` as a dev-dependency for `McuFixtureLibrary` only (the guards forbid an
   in-tree dev-dependency to the leaves and the sub-solvers, none of which needs it).

---

## Test Coverage Matrix

> Generated from the codebase, `CLAUDE.md` ("Tests", "Build and test", "Code rules") and the spec. Guidelines found: `CLAUDE.md`, `crates/piperine-repository-guards/tests/suite/suite_hygiene.rs`, `crates/piperine-repository-guards/data/target_plan.tsv`.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| IR (`piperine-ir`) | unit | `Ir::check` refuses each forbidden part of an external body; print/parse round trip | `crates/piperine-ir/tests/model/*.rs` | Run ir-model |
| Front end (`pom/`, `types/`, `elaboration/`, refusal table) | unit | each code (`E0371`, `E0372` link missing, `E0374`, `P0001` for `"osdi"`) with its span; link resolution (relative, absolute, no directory); bundle flattening order | `crates/piperine-language/tests/{pom,types_modules,elab_structure}/*.rs`, `tests/refusals.rs` | Run lang-pom; Run lang-types-modules; Run lang-elab-structure; Run lang-refusals |
| `std::mcu` | integration | declarations, params and `where` clauses from source; the electrical behavior of PIN-01 to PIN-12 through `Session` | `crates/piperine-language/tests/std/*.rs`, `crates/piperine-api/tests/session/*.rs` | Run lang-std; Run api-mcu |
| Plan | unit | the interface shape of `McuIo` (positions, layouts, counts, initial values, directions); fusion exclusion; listed params passed | `crates/piperine-plan/tests/{shape,circuit}/*.rs` | Run plan-shape; Run plan-circuit |
| Transpiler loading and descriptor check | integration | every `E0372` cause and every `E0373` difference, each from a fixture library; the content-addressed copy | `crates/piperine-transpile/tests/compile/*.rs` | Run transpile-compile |
| ABI (`piperine-abi`) | unit | the `TEXT` leaf validates; `REVISION` held to its sources | `crates/piperine-abi/tests/contract/*.rs` | Run abi-contract |
| `piperine-mcu` | unit + integration | 1:1 to FW, SYNC, PIN-09 to PIN-11 and SER-02; every edge case of the spec; the device in-process through `piperine-device-fixtures` and the digital solver | `crates/piperine-mcu/src/**` (unit), `crates/piperine-mcu/tests/device/*.rs` | Run mcu; Run mcu-nostd |
| Host (`piperine-api`, `piperine-cli`, root integrated) | integration | each host criterion through `Session` or the binary: open failures, run faults, records, determinism | `crates/piperine-api/tests/{session,records}/*.rs`, `crates/piperine-cli/tests/commands/*.rs`, `tests/integrated/*.rs` | Run api-cosim; Run api-records; Run cli-commands; Run integrated |
| Guards | integration | the dependency rows of DOC-04 and the crate rows of the new crates | `crates/piperine-repository-guards/tests/boundaries/*.rs` | Run guards-boundaries |
| Spec, ABI text, `GAPS.md` | review + text check | each amendment of design §6.1 and the L33 row, checked by text and judged by the phase verifier | `docs/spec/`, `docs/abi/`, `GAPS.md` | the lone `grep` proofs of C59 to C61 |
| Fixture libraries (`piperine-mcu-fixtures`) | unit | each library builds through `McuFixtureLibrary` once per process; the generic firmware compiles against the mock; the libraries themselves are exercised by every test that loads them | `crates/piperine-mcu-fixtures/src/**` (unit tests of the `rlib`, no integration target) | `cargo test -p piperine-mcu-fixtures --lib` |
| Verification, review, merge tasks | review | judged by an agent who wrote none of the phase | `.specs/features/mcu-cosim/verification*.md` | none: review |

## Gate Check Commands

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | every task | the `**Build**` line, then the task's `Gate` line (its crate's targets) |
| Full | a phase's verification task | every `Run` line the phase's tasks name, on the merged lane branch |
| Build | once, T53 | the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace` once with ngspice on `PATH`; the buck stage of that README |

---

## Execution Plan

Phases are ordered by dependency; the lanes and waves above say which run at once. Each diagram lists the
dependencies inside its phase, one `A -> B` per line (B depends on A); a dependency on an earlier phase is in the
task's `Depends on` only.

| Phase | Content | Tasks | Lane |
| --- | --- | --- | --- |
| 1 | `extern "cosim"` in the language and the IR | T1–T7 | A |
| 2 | ABI items D6, D7 and the fixture devices | T8–T12 | C |
| 3 | `piperine-mcu`: time, the firmware thread, the HAL | T13–T21 | B |
| 4 | `McuDevice`: shape, lifecycle, reaction, export | T22–T26 | B |
| 5 | Plan and transpiler: interface, fusion, params, loading, descriptor check, binding | T27–T33 | A1, A2 |
| 6 | Session, records, CLI, Part III text, `GAPS.md` | T34–T39 | A |
| 7 | `std::mcu` and the test firmwares | T40–T44 | B (T40), A |
| 8 | End to end, failures, guards | T45–T49 | A, B, C |
| 9 | Documents of record reviewed; the feature Verifier | T50–T51 | one |
| 10 | The merge and the full gate | T52–T53 | one |

### Phase 1: `extern "cosim"` in the language and the IR

```
T1 -> T5
T3 -> T5
T4 -> T5
T2 -> T6
T3 -> T6
T1 -> T7
T2 -> T7
T3 -> T7
T4 -> T7
T5 -> T7
T6 -> T7
```

### Phase 2: ABI items D6, D7 and the fixture devices

```
T8 -> T10
T9 -> T10
T8 -> T11
T9 -> T11
T8 -> T12
T9 -> T12
T10 -> T12
T11 -> T12
```

### Phase 3: `piperine-mcu`: time, the firmware thread, the HAL

```
T13 -> T14
T14 -> T15
T15 -> T16
T16 -> T17
T16 -> T18
T16 -> T19
T14 -> T20
T13 -> T21
T14 -> T21
T15 -> T21
T16 -> T21
T17 -> T21
T18 -> T21
T19 -> T21
T20 -> T21
```

### Phase 4: `McuDevice`

```
T22 -> T23
T23 -> T24
T24 -> T25
T22 -> T26
T23 -> T26
T24 -> T26
T25 -> T26
```

### Phase 5: Plan and transpiler

```
T27 -> T31
T30 -> T31
T28 -> T32
T29 -> T32
T31 -> T32
T27 -> T33
T28 -> T33
T29 -> T33
T30 -> T33
T31 -> T33
T32 -> T33
```

### Phase 6: Session, records, CLI, Part III text, `GAPS.md`

```
T34 -> T35
T35 -> T36
T34 -> T37
T34 -> T38
T34 -> T39
T35 -> T39
T36 -> T39
T37 -> T39
T38 -> T39
```

### Phase 7: `std::mcu` and the test firmwares

```
T40 -> T41
T41 -> T42
T42 -> T43
T40 -> T44
T41 -> T44
T42 -> T44
T43 -> T44
```

### Phase 8: End to end, failures, guards

```
T45 -> T49
T46 -> T49
T47 -> T49
T48 -> T49
```

### Phase 9: Documents of record reviewed; the feature Verifier

```
T50 -> T51
```

### Phase 10: The merge and the full gate

```
T52 -> T53
```

---

## Task Breakdown

### Phase 1: `extern "cosim"` in the language and the IR

#### T1: `ExternalBody` in the IR

**What**: Add `ExternalBody { abi: ExternalAbi, library: PathBuf, model: Option<String>, origin }` and `ExternalAbi::Cosim` to `piperine-ir`, the field `BodyData.external: Option<ExternalBody>`, `IrBuilder::external(body, ExternalBody)`, its print/parse form, and the `Ir::check` rules of design §2.2 (no `analog`, reactions, events, drives, children, streams or nodes; every carrier a port).
**Where**: `crates/piperine-ir/src/model/body.rs`
**Depends on**: None
**Reuses**: the body records and their printer/parser in `crates/piperine-ir/src/model/print/` and `reading/`
**Requirement**: EXT-01
**Touches**: `piperine-ir` (model, builder, check, printer, parser); test module `crates/piperine-ir/tests/model/external_body.rs`. The crate stays a leaf.
**Executor**: Sonnet

**Done when**:

- [x] `external_body_round_trips_through_print_and_parse` and `check_refuses_an_external_body_with_behavior_nodes_or_children` pass (Run ir-model)
- [x] `piperine-ir` has no new in-tree dependency
- [x] Gate passes; no test of `piperine-ir` removed

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-ir`
**Commit**: `feat(ir): an external body carries its abi, library and model`

---

#### T2: `E0371` for an unknown ABI string

**What**: Report `E0371` at the string, beside `E0370`, for an ABI string other than `"osdi"` and `"cosim"` (and `"intrinsic"` inside `std`).
**Where**: `crates/piperine-language/src/pom/resolve/shape.rs`
**Depends on**: None
**Requirement**: EXT-09
**Touches**: `piperine-language` (`pom/resolve`); test module `crates/piperine-language/tests/pom/extern_abi.rs`
**Executor**: Sonnet

**Done when**:

- [x] `unknown_abi_string_is_e0371` passes and reads the code and the span of the string (Run lang-pom)
- [x] `"osdi"`, `"cosim"` and the `std` `"intrinsic"` modules raise no `E0371`
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-language --test pom`
**Commit**: `feat(language): report e0371 for an unknown extern abi string`

---

#### T3: `E0374` and the placement of a `"cosim"` module

**What**: Check the ports of a `"cosim"` module (a one-driver discrete carrier with a direction, an array of them, or (D9) a bundle all of whose leaves are such) and report `E0374` at the port; admit a `"cosim"` module in the placement path as an ordinary module; keep the `ValueForm::ExternModule` refusal for `"osdi"` only, its row text `extern "osdi" module`, owner `foreign-models`, in the refusal table and `refusal_ledger.tsv`.
**Where**: `crates/piperine-language/src/types/module/body.rs`
**Depends on**: None
**Requirement**: EXT-08, EXT-10
**Touches**: `piperine-language` (`types/module/body.rs`, `types/value/call.rs`, `refusal/forms.rs`), `crates/piperine-language/tests/support/refusal_ledger.tsv`; test modules `crates/piperine-language/tests/types_modules/extern_cosim.rs` and `crates/piperine-language/tests/refusals.rs`
**Executor**: Opus (the D9 bundle rule and directions through nested bundles)

**Done when**:

- [x] `port_kind_outside_the_abi_is_e0374` (an `Electrical` port, a port with no direction, a bundle with one continuous leaf) and `bundle_of_directed_discrete_leaves_is_accepted` pass (Run lang-types-modules)
- [x] `extern_osdi_module_is_refused_by_name` passes: `P0001` naming `extern "osdi" module`, owner `foreign-models` (Run lang-refusals)
- [x] Gate passes; the refusal-ledger tests of `piperine-language` are green

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-language --test types_modules && cargo test -p piperine-language --test refusals`
**Commit**: `feat(language): check cosim ports and refuse only extern osdi`

---

#### T4: `LinkTarget` resolves `#[link]`

**What**: `LinkTarget` resolves the `#[link]` path of an `extern` module as `IncludedFiles` does: relative to the directory of the declaring source, absolute as is; `E0372` "`#[link]` missing" when absent, and `E0372` with `NoDirectory` for a source with no directory. It never opens the file.
**Where**: `crates/piperine-language/src/elaboration/value/link.rs`
**Depends on**: None
**Reuses**: `crates/piperine-language/src/elaboration/value/files.rs` (`IncludedFiles`)
**Requirement**: EXT-01, EXT-04
**Touches**: `piperine-language` (`elaboration/value`); test module `crates/piperine-language/tests/elab_structure/extern_cosim.rs`
**Executor**: Sonnet

**Done when**:

- [x] `link_path_resolves_against_the_declaring_directory` (relative and absolute) and `missing_link_is_e0372` (absent `#[link]`, and a source with no directory) pass (Run lang-elab-structure)
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-language --test elab_structure`
**Commit**: `feat(language): resolve the link path of an extern module`

---

#### T5: Lower an `extern "cosim"` module into an external body

**What**: Elaboration lowers a `"cosim"` module into a body with its carriers (a bundle port flattened into its leaves in field order, as §7 rule 14 does) and its listed params with their defaults, no behavior, and the `ExternalBody` of T1 with the path of T4. The POM is read, never written.
**Where**: `crates/piperine-language/src/elaboration/structure.rs`
**Depends on**: T1, T3, T4
**Requirement**: EXT-01, EXT-11
**Touches**: `piperine-language` (`elaboration/`); test module `crates/piperine-language/tests/elab_structure/extern_cosim.rs`
**Executor**: Opus (elaboration under the POM rule; the flattening order)

**Done when**:

- [x] `bundle_port_flattens_in_field_order` and `listed_params_are_lowered_with_their_defaults` pass, reading the `Ir` (Run lang-elab-structure)
- [x] A design that places the module elaborates; no POM type gains a field
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-language --test elab_structure`
**Commit**: `feat(language): lower an extern cosim module into an external body`

---

#### T6: Part III text for D9, `E0371` and `E0374`

**What**: Write the §8.5.11 amendment of design §6.1 (a `"cosim"` port may be a bundle of one-driver directed discrete leaves, standing for its leaves in field order), marked **PARA REVISÃO**; update Appendix G D11 to list `E0371` and `E0374` as reported; delete the rows of `E0371` and `E0374` from `code_owners.tsv` now that the language raises them.
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T2, T3
**Requirement**: DOC-02
**Touches**: `docs/spec/part_iii_structure.md`, `docs/spec/appendix_g_scope.md`, `crates/piperine-language/tests/support/code_owners.tsv`
**Executor**: Sonnet

**Done when**:

- [x] The amendment is in §8.5.11 with its **PARA REVISÃO** mark
- [x] `cargo test -p piperine-language --test spec_structure` and `cargo test -p piperine-repository-guards --test documentation` pass
- [x] Gate passes

**Tests**: integration (the spec-text guards)
**Gate**: quick - `cargo test -p piperine-language --test spec_structure && cargo test -p piperine-repository-guards --test documentation`
**Commit**: `docs(spec): cosim ports may be bundles of directed discrete leaves`

---

#### T7: Verify phase 1

**What**: An Opus agent that wrote none of T1 to T6 judges C1 (language half), C4 (`E0372` link half), C8, C9, C10 and C11 (lowering half), runs each `Run` line of the phase, tries inputs nobody named (nested bundles, arrays of bundles, a `#[link]` with `..`), checks the regressions against `feature/mcu-cosim` at the phase's start and new silent values, and writes its findings in `verification-phases.md`, section "Phase 1".
**Where**: `.specs/features/mcu-cosim/verification-phases.md`
**Depends on**: T1, T2, T3, T4, T5, T6
**Requirement**: EXT-01, EXT-04, EXT-08, EXT-09, EXT-10, EXT-11, DOC-02
**Touches**: none outside `.specs/`
**Executor**: Opus (verifier)

**Done when**:

- [ ] Every finding is closed by a commit, or none is open
- [ ] Lane A merges into `feature/mcu-cosim`

**Tests**: review
**Gate**: full - Run ir-model, Run lang-pom, Run lang-types-modules, Run lang-refusals, Run lang-elab-structure
**Commit**: `docs(specs): verify mcu-cosim phase 1`

---

### Phase 2: ABI items D6, D7 and the fixture devices

#### T8: The `TEXT` leaf

**What**: Add `leaf::TEXT` (12): UTF-8 bytes, `count` the capacity, zero-padded; a reader stops at the first zero. Validation accepts it in a record-stream layout and `ShapeBuilder` can declare it.
**Where**: `crates/piperine-abi/src/raw/constants.rs`
**Depends on**: None
**Requirement**: SER-01
**Touches**: `piperine-abi` (`raw/constants.rs`, `validate/`, the builder); test module `crates/piperine-abi/tests/contract/text_leaf.rs`
**Executor**: Sonnet

**Done when**:

- [x] `text_leaf_validates_in_a_record_layout` and `text_leaf_reads_up_to_the_first_zero` pass (Run abi-contract)
- [x] Gate passes; `piperine-abi` stays a leaf

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-abi`
**Commit**: `feat(abi): a text leaf for utf-8 record fields`

---

#### T9: The ABI revision

**What**: `piperine-abi` gains `REVISION`, held to its sources by a test (a digest of the `#[repr(C)]` sources recorded beside the number: a change of the sources without a new number fails), and a way for a Rust producer to write `piperine-abi r<N>` into `Library.build`. Generated device code keeps its own build string.
**Where**: `crates/piperine-abi/src/raw/library.rs`
**Depends on**: None
**Requirement**: FAIL-04
**Touches**: `piperine-abi` (`raw/`); test module `crates/piperine-abi/tests/contract/revision.rs`
**Executor**: Sonnet

**Done when**:

- [x] `revision_is_held_to_the_abi_sources` and `revised_build_string_names_the_revision` pass (Run abi-contract)
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-abi`
**Commit**: `feat(abi): a revision number held to the abi sources`

---

#### T10: ABI text for `TEXT` and the revision

**What**: Write ABI §1.6 (the leaf `TEXT` 12) and the ABI §11 rule (the revision, the build string, the loader's refusal; a build string of another form is checked by §11.3 alone) of design §6.1, each marked **PARA REVISÃO**.
**Where**: `docs/abi/part_i_packaging.md`
**Depends on**: T8, T9
**Requirement**: DOC-03
**Touches**: `docs/abi/part_i_packaging.md`, `docs/abi/part_iv_conformance.md`
**Executor**: Sonnet

**Done when**:

- [x] Both texts are in place with their marks; C61 passes
- [x] `cargo test -p piperine-repository-guards --test documentation` passes

**Tests**: integration (the documentation guard)
**Gate**: quick - `cargo test -p piperine-repository-guards --test documentation`
**Commit**: `docs(abi): the text leaf and the revision rule`

---

#### T11: The fixture crate and its hand-written devices

**What**: Create the test-only crate `piperine-mcu-fixtures` (`rlib` + one `[[example]]` `cdylib` per library, `publish = false`) with `McuFixtureLibrary::path(name)` (planning decision 1) and the hand-written ABI devices the loader, descriptor-check and records tests use: one good device of `McuIo`'s shape (and a serial record stream of `TEXT`); a library of several device types; a library with no `piperine_abi_1`; one device per `E0373` difference (port count, layout, element count, initial value, direction both ways, param name and layout, a reaction without `IRREVERSIBLE`, a continuous port); a library whose build names another revision. Add the crate's rows: workspace members and `default-members`, `DEFAULT_MEMBERS`, `KEPT_CRATES`, `DOCUMENTED_ARROWS` (`piperine-abi` only for now), the `CLAUDE.md` and `ARCHITECTURE.md` crate tables.
**Where**: `crates/piperine-mcu-fixtures/src/lib.rs`
**Depends on**: T8, T9
**Requirement**: DOC-04
**Touches**: new crate `crates/piperine-mcu-fixtures/`, root `Cargo.toml`, `Cargo.lock`, `crates/piperine-repository-guards/tests/boundaries/`, `CLAUDE.md`, `ARCHITECTURE.md`
**Executor**: Opus (nested cargo build, one library per example, its own target directory, `--offline`)

**Done when**:

- [x] The unit test `path_builds_each_library_once` passes: `McuFixtureLibrary::path` returns an existing file and a second call does not rebuild
- [x] Every target of `piperine-repository-guards` passes with the new crate
- [x] Gate passes

**Tests**: unit (the `rlib`'s own unit tests; the libraries are exercised by every test that loads them)
**Gate**: quick - `cargo test -p piperine-mcu-fixtures --lib && cargo test -p piperine-repository-guards`
**Commit**: `test(mcu): the fixture crate and the hand-written cosim devices`

---

#### T12: Verify phase 2

**What**: An Opus agent that wrote none of T8 to T11 judges the `TEXT` leaf and the revision against ABI §1.6 and §11 as amended, C61 and the abi-contract half of C57, checks that every fixture device differs from the good one in exactly the one way its name says, and writes `verification-phases.md`, section "Phase 2".
**Where**: `.specs/features/mcu-cosim/verification-phases.md`
**Depends on**: T8, T9, T10, T11
**Requirement**: SER-01, FAIL-04, DOC-03, DOC-04
**Touches**: none outside `.specs/`
**Executor**: Opus (verifier)

**Done when**:

- [ ] Every finding is closed by a commit, or none is open
- [ ] Lane C merges into `feature/mcu-cosim`

**Tests**: review
**Gate**: full - Run abi-contract; `cargo test -p piperine-repository-guards`
**Commit**: `docs(specs): verify mcu-cosim phase 2`

---

### Phase 3: `piperine-mcu`: time, the firmware thread, the HAL

#### T13: The crate `piperine-mcu` and the analog traits

**What**: Create `piperine-mcu` (workspace member, in `default-members`): feature `simulator` (default, turns on `std` and the optional `piperine-abi`), `embedded-hal = "1"`; with `default-features = false` it is `#![no_std]` and holds `analog::{AnalogInput, AnalogOutput, AnalogChannelError}` only. Add its rows: members, `DEFAULT_MEMBERS`, `KEPT_CRATES`, `DOCUMENTED_ARROWS` (`piperine-abi`), `target_plan.tsv` (`piperine-mcu 1`), the `CLAUDE.md` and `ARCHITECTURE.md` crate tables.
**Where**: `crates/piperine-mcu/src/analog.rs`
**Depends on**: None
**Requirement**: FW-05, FW-06, DOC-04
**Touches**: new crate `crates/piperine-mcu/`, root `Cargo.toml`, `Cargo.lock`, `crates/piperine-repository-guards/` (rows), `CLAUDE.md`, `ARCHITECTURE.md`
**Executor**: Sonnet

**Done when**:

- [x] `cargo build -p piperine-mcu --no-default-features` finishes (Run mcu-nostd)
- [x] Every target of `piperine-repository-guards` passes
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo build -p piperine-mcu --no-default-features && cargo test -p piperine-mcu && cargo test -p piperine-repository-guards`
**Commit**: `feat(mcu): the piperine-mcu crate and its analog traits`

---

#### T14: `Tick` and the costs

**What**: `Tick(u64)`, ticks of the session's `RESOLUTION`; the conversion of `call_cost`, `loop_cost` and `lookahead` rounded up; a cost under one tick is an error naming the param and the resolution; a param not finite or not positive is an error naming it.
**Where**: `crates/piperine-mcu/src/tick.rs`
**Depends on**: T13
**Requirement**: SYNC-01, SYNC-05, SYNC-16
**Touches**: `piperine-mcu`
**Executor**: Sonnet

**Done when**:

- [x] Unit tests cover rounding up, under one tick, zero, negative, NaN and infinity
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): firmware time in ticks of the session resolution`

---

#### T15: `FirmwareLink` and the firmware thread

**What**: The pair of `mpsc` channels between the solver thread and one firmware thread (`std::thread::Builder`, 8 MiB stack, named `mcu:<instance>`); `Resume`/`Stop` one way, `Yield`/`Panicked` the other; the thread runs only between a `Resume` and its `Yield`; its top `catch_unwind` turns a panic into `Panicked { message, at }` and recognises the orderly `Stopped` unwind; `recv_timeout(watchdog)` reports a hang; on drop a parked thread is stopped and joined, a spinning one is detached and logged (design §3.2, §3.5, §3.6).
**Where**: `crates/piperine-mcu/src/link.rs`
**Depends on**: T14
**Requirement**: SYNC-10, SYNC-15, FAIL-01, FAIL-02
**Touches**: `piperine-mcu`
**Executor**: Opus (the thread and lockstep core)

**Done when**:

- [x] `firmware_runs_only_between_resume_and_yield`, `stop_unwinds_and_joins_the_thread`, `panic_becomes_panicked_with_message_and_time` and `no_yield_within_watchdog_is_reported` pass (Run mcu)
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): run the firmware on its own thread in lockstep`

---

#### T16: `FirmwareClock`

**What**: The thread-local `Rc<FirmwareClock>` shared by `Mcu` and its handles: the firmware time, `call_cost` per call (act at `t`, return at `t + call_cost`), `delay` (return at `t + d` rounded up, no other cost), `loop_cost` after each `loop_once`, the buffer of `Effect`s in firmware order, the yield of a read (`Wait::Digital`, `Wait::Analog`) and of a passed horizon (`Wait::Time`), and outputs that never stop the firmware.
**Where**: `crates/piperine-mcu/src/clock.rs`
**Depends on**: T15
**Requirement**: SYNC-02, SYNC-03, SYNC-04, SYNC-06, SYNC-09
**Touches**: `piperine-mcu`
**Executor**: Opus (the lockstep core)

**Done when**:

- [x] Unit tests drive the clock through a scripted solver side and pin each time rule and each `Wait`
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): the firmware clock, its effects and its waits`

---

#### T17: `Mcu` and the digital handles

**What**: `Mcu::output`, `input(n, Pull)`, `flex(n)` and the owned handles `OutputPin`, `InputPin`, `FlexPin` implementing `embedded_hal::digital::{ErrorType, InputPin, OutputPin, StatefulOutputPin}`; `PinError::Unknown` for a level X or Z (`ErrorKind::Other`); a pin out of range or taken twice panics naming it (design §5.2, the table of §4.2).
**Where**: `crates/piperine-mcu/src/digital.rs`
**Depends on**: T16
**Requirement**: FW-04, FW-08, PIN-06, PIN-12
**Touches**: `piperine-mcu` (`digital.rs`, `mcu.rs`)
**Executor**: Sonnet

**Done when**:

- [x] `handles_implement_the_embedded_hal_traits` (a generic function per trait, called with each handle), `taking_a_channel_twice_or_out_of_range_panics_naming_it`, `unknown_level_reads_as_pin_error_unknown` and `flex_pin_modes_map_to_drive_and_pull_codes` pass (Run mcu)
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): digital pins over embedded-hal`

---

#### T18: ADC, DAC and PWM handles

**What**: `Mcu::adc(k)`, `dac(k)`, `pwm(n, frequency_hz)`: `AdcChannel: AnalogInput`, `DacChannel: AnalogOutput` (a code above `2^dac_bits − 1` returns `AnalogChannelError::OutOfRange` and changes nothing), `PwmPin: embedded_hal::pwm::SetDutyCycle` with `max_duty_cycle() = u16::MAX`; a period under 2 ticks panics naming the frequency and the resolution; a channel out of range or taken twice panics naming it.
**Where**: `crates/piperine-mcu/src/channels.rs`
**Depends on**: T16
**Requirement**: FW-04, FW-08, PIN-09, PIN-10
**Touches**: `piperine-mcu` (`channels.rs`, `mcu.rs`)
**Executor**: Sonnet

**Done when**:

- [x] `dac_code_above_range_is_out_of_range_and_changes_nothing` and `pwm_period_under_two_ticks_panics_naming_it` pass (Run mcu); `handles_implement_the_embedded_hal_traits` covers the PWM and analog handles
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): adc, dac and pwm handles`

---

#### T19: Serial and delay

**What**: `Mcu::serial()` returns `Serial: core::fmt::Write`: each line ending in `\n` becomes one `Effect::Line`, a line over 256 bytes becomes consecutive lines of at most 256 bytes split at a character boundary; `Mcu::delay()` returns `McuDelay: DelayNs`; `Mcu` also implements `DelayNs` and has `delay_ms`, `delay_us`, `millis`, `micros`, `now_seconds` (each a call that costs `call_cost`, the delays excepted).
**Where**: `crates/piperine-mcu/src/serial.rs`
**Depends on**: T16
**Requirement**: FW-04, FW-07, SER-02, SYNC-03
**Touches**: `piperine-mcu` (`serial.rs`, `mcu.rs`)
**Executor**: Sonnet

**Done when**:

- [x] `writeln_prints_one_line` and `long_line_splits_into_256_byte_records_at_char_boundary` (a multi-byte character across byte 256) pass (Run mcu)
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): serial lines and delays`

---

#### T20: `PwmGenerator`

**What**: One generator per pin: `{ start, period, duty }`, the period in ticks **not rounded** and the duty a fraction (PIN-10); the edges high at `start + round(k·period)` and low at `start + round((k + duty)·period)`, each instant rounded on its own, given by a cursor in windows up to the next wake (the first window includes `start`), in increasing order; two edges on one tick leave the later; duty 0 or full gives a level and no edges; a later write to the pin ends the generator from its instant (design §4.4).
**Where**: `crates/piperine-mcu/src/pwm.rs`
**Depends on**: T14
**Requirement**: PIN-10, PIN-11
**Touches**: `piperine-mcu`
**Executor**: Sonnet

**Done when**:

- [x] `edges_at_k_over_f_and_duty_until_next_write`, `duty_zero_or_full_holds_a_level` and `later_plain_write_wins_from_its_instant` pass (Run mcu)
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): the pwm generator commits edges in windows`

---

#### T21: Verify phase 3

**What**: An Opus agent that wrote none of T13 to T20 judges the checks of the phase (C18, C19, C21, C22, C32, C37, C46 to C48, C51, C65) and the `link.rs`/`clock.rs` concurrency (no path where the firmware and the caller run at once; no lost `Stop`; no panic escaping the thread), tries inputs nobody named, and writes `verification-phases.md`, section "Phase 3".
**Where**: `.specs/features/mcu-cosim/verification-phases.md`
**Depends on**: T13, T14, T15, T16, T17, T18, T19, T20
**Requirement**: FW-04, FW-05, FW-07, FW-08, SYNC-10, SYNC-15, PIN-09, PIN-10, PIN-11, SER-02
**Touches**: none outside `.specs/`
**Executor**: Opus (verifier)

**Done when**:

- [ ] Every finding is closed by a commit, or none is open

**Tests**: review
**Gate**: full - Run mcu; Run mcu-nostd
**Commit**: `docs(specs): verify mcu-cosim phase 3`

---

### Phase 4: `McuDevice`

#### T22: `McuShape`

**What**: Build the device shape of design §3.1 once with `ShapeBuilder`: the ports in the field order of `McuIo`, the four `STRUCTURAL` params, `transient`, `resolution`, the private `serial` record stream of `{ text: TEXT × 256 }`, the events `start`, `wake`, `adc_ready`, the digital function `adc_reply_changed`, and the reaction `run` with `IRREVERSIBLE` and its commit sites (`wake` with `REPLACES_PENDING`).
**Where**: `crates/piperine-mcu/src/shape.rs`
**Depends on**: T13 (and T8, phase 2)
**Requirement**: SYNC-14, SER-01, FAIL-05
**Touches**: `piperine-mcu`
**Executor**: Sonnet

**Done when**:

- [x] `run_reaction_is_irreversible`, `params_are_structural` and `ports_follow_the_mcu_io_field_order` pass (Run mcu); the shape passes `piperine-abi` validation
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): the device shape of the mcu core`

---

#### T23: `McuDevice` create, start and stop

**What**: `McuDevice<F>: DeviceImplementation`: `create` faults on a `panic = "abort"` build and on a param not finite or not positive; at `start` with `transient` false it commits nothing (the ports' initial values hold); with `transient` true it stops a thread left from an earlier analysis, checks the costs against the resolution (SYNC-05) and spawns a new thread whose first act is `F::setup`; `destroy` stops and joins (design §3.4 step 1, §3.5).
**Where**: `crates/piperine-mcu/src/device.rs`
**Depends on**: T22 (and T15, phase 3)
**Requirement**: SYNC-05, SYNC-12, SYNC-13, SYNC-15, SYNC-16, FAIL-03
**Touches**: `piperine-mcu` (dev-dependency `piperine-device-fixtures`); test target `crates/piperine-mcu/tests/device/` (`main.rs`, `lifecycle.rs`)
**Executor**: Opus (the lockstep core)

**Done when**:

- [x] `cost_under_one_tick_faults_naming_param_and_resolution`, `each_transient_restarts_from_setup`, `non_transient_analysis_holds_initial_outputs`, `abort_build_check_faults_at_create`, `non_finite_or_non_positive_param_faults_naming_it` and `two_instances_run_their_own_threads` pass (Run mcu)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): create, start and stop the firmware core`

---

#### T24: The reaction `run`

**What**: Design §3.4 steps 2 to 7: answer the pending `Wait` (the `level` snapshot of the microstep; an ADC reply whose sequence matches, else a fault); `Resume`, receive `Yield` or fault (panic, watchdog) naming the instance path and the firmware time; commit each `Effect` at `(at − now) × resolution` in increasing `at` per site; commit the PWM edges up to the next wake; commit `wake` (or `adc_request[k] = sequence + 1` at `after = 0`); return `Continue`.
**Where**: `crates/piperine-mcu/src/reaction.rs`
**Depends on**: T23 (and T16 to T20, phase 3)
**Requirement**: FW-03, SYNC-01, SYNC-02, SYNC-04, SYNC-06, SYNC-07, SYNC-08, SYNC-09, SYNC-11, PIN-10
**Touches**: `piperine-mcu`; test module `crates/piperine-mcu/tests/device/timing.rs`
**Executor**: Opus (the lockstep core)

**Done when**:

- [x] `setup_once_then_loop_until_the_end`, `firmware_time_starts_at_zero_in_resolution_ticks`, `a_call_acts_at_t_and_returns_at_t_plus_call_cost`, `delay_returns_at_t_plus_d_rounded_up`, `next_loop_starts_at_loop_cost_after_return`, `an_output_lands_at_its_firmware_time_ahead_of_the_solver`, `digital_read_sees_the_level_of_its_microstep`, `adc_reply_answers_the_pending_read`, `run_ahead_is_bounded_by_lookahead`, `pwm_edges_are_committed_up_to_the_next_wake`, `setup_without_hal_call_starts_loop_at_loop_cost` and `device_runs_are_identical` pass (Run mcu)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): the run reaction commits the firmware's effects`

---

#### T25: `Firmware` and the export

**What**: The trait `Firmware: Sized + 'static` (not `Send`: design §5.1) with `setup`, `loop_once` and the provided `export()`; `McuLibraries`, the write-once registry keyed by `TypeId` that returns one `&'static RawLibrary` per firmware type (one device type `mcu`, its build string naming the ABI revision of T9).
**Where**: `crates/piperine-mcu/src/firmware.rs`
**Depends on**: T24 (and T9, phase 2)
**Requirement**: FW-01, FW-02
**Touches**: `piperine-mcu`
**Executor**: Sonnet

**Done when**:

- [x] `export_returns_one_device_type` and `export_is_stable_per_firmware_type` pass (Run mcu)
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-mcu`
**Commit**: `feat(mcu): the firmware trait and its library export`

---

#### T26: Verify phase 4

**What**: An Opus agent that wrote none of T22 to T25 judges C15, C17, C23 to C29, C31, C34 to C36, C63, C64, C67 and the device half of C47, against the ABI rules the reaction relies on (§8.5 `IRREVERSIBLE`, §9.2 replacement of pending commits, §12.3 commits on the reaction's thread), tries inputs nobody named, and writes `verification-phases.md`, section "Phase 4".
**Where**: `.specs/features/mcu-cosim/verification-phases.md`
**Depends on**: T22, T23, T24, T25
**Requirement**: FW-01, FW-03, SYNC-01 to SYNC-09, SYNC-12 to SYNC-14
**Touches**: none outside `.specs/`
**Executor**: Opus (verifier)

**Done when**:

- [ ] Every finding is closed by a commit, or none is open
- [ ] Lane B merges into `feature/mcu-cosim`

**Tests**: review
**Gate**: full - Run mcu; Run mcu-nostd
**Commit**: `docs(specs): verify mcu-cosim phase 4`

---

### Phase 5: Plan and transpiler

#### T27: `BodyPlan::interface`

**What**: The interface shape of an external body from the `PinLayout` rules every body uses: one `PORT` discrete pin per carrier port in port order (layout, `element_count`, initial value), one `PARAMETER` pin per listed param, no functions or reactions, and `InterfacePort { position, direction }` beside it.
**Where**: `crates/piperine-plan/src/plan/interface.rs`
**Depends on**: T1 (phase 1)
**Reuses**: `crates/piperine-plan/src/pin.rs`, `array.rs`
**Requirement**: EXT-05
**Touches**: `piperine-plan`; test module `crates/piperine-plan/tests/shape/interface.rs`
**Executor**: Sonnet

**Done when**:

- [x] `mcu_io_interface_shape` pins positions, layouts, element counts, initial values and directions of a bundle port (Run plan-shape)
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-plan`
**Commit**: `feat(plan): the interface shape of an external body`

---

#### T28: External bodies are never fused

**What**: `FusionPlan::of` excludes every instance of an external body with `FusionExclusion::External`.
**Where**: `crates/piperine-plan/src/fusion/exclusion.rs`
**Depends on**: T1 (phase 1)
**Requirement**: EXT-14
**Touches**: `piperine-plan`; test module `crates/piperine-plan/tests/circuit/external.rs`
**Executor**: Sonnet

**Done when**:

- [x] `cosim_instance_is_never_fused` passes, with a digital neighbour that would otherwise fuse (Run plan-circuit)
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-plan`
**Commit**: `feat(plan): never fuse an external instance`

---

#### T29: Every listed param reaches an external instance

**What**: `PlanNetlist` passes every listed param of an external body's instance, the default included (design R2), so the MSL default wins over the descriptor's; a descriptor param the body does not list is not passed.
**Where**: `crates/piperine-plan/src/netlist.rs`
**Depends on**: T1 (and T5, phase 1)
**Requirement**: EXT-11
**Touches**: `piperine-plan`; test module `crates/piperine-plan/tests/circuit/external.rs`
**Executor**: Sonnet

**Done when**:

- [x] `every_listed_param_reaches_the_instance` passes for a bound value and for a default (Run plan-circuit)
- [x] Gate passes

**Tests**: unit
**Gate**: quick - `cargo test -p piperine-plan`
**Commit**: `feat(plan): pass every listed param of an external instance`

---

#### T30: `ExternalLibrary::open`

**What**: Read the file, hash it, copy it to the cache entry `<cache>/rust/external-<sha256>/<sha256>.<ext>` (`Cache::external`, in the cache's private directory, under its bound), open the copy and leak the handle; check `Library.size` and `minor` (ABI §11.3) and the revision (D7); choose the device type (`model` named, else exactly one); every failure is `TranspileError::External { code: "E0372", module, origin, path, cause }`, the revision failure naming both revisions.
**Where**: `crates/piperine-transpile/src/load/external.rs`
**Depends on**: T9, T11 (phase 2)
**Reuses**: `crates/piperine-transpile/src/load.rs` (`Loaded::open`)
**Requirement**: EXT-01, EXT-02, EXT-03, EXT-04, EXT-12, FAIL-04
**Touches**: `piperine-transpile` (dev-dependency `piperine-mcu-fixtures`); test module `crates/piperine-transpile/tests/compile/external_library.rs`
**Executor**: Opus (the loading)

**Done when**:

- [x] `single_device_type_binds_without_model`, `model_names_the_device_type`, `each_open_failure_is_e0372_with_path_and_cause` (missing, unopenable, no symbol, several types and no model, unknown model, size, minor, revision) and `rebuilt_file_loads_anew` pass (Run transpile-compile)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-transpile --test compile`
**Commit**: `feat(transpile): open an external library by content address`

---

#### T31: `DescriptorCheck`

**What**: `DescriptorCheck::first_difference(interface, descriptor)` returns the first difference as `E0373` text in the order of design §2.4: ports (count, table, layout without field names, element count, initial value), direction (an `out` port is committed by some reaction, an `in` port by none), listed params (name, layout, element count), every reaction `IRREVERSIBLE`.
**Where**: `crates/piperine-transpile/src/descriptor_check.rs`
**Depends on**: T27, T30
**Reuses**: the layout helpers of `crates/piperine-transpile/src/shape_check.rs`
**Requirement**: EXT-05, EXT-06, EXT-07
**Touches**: `piperine-transpile`; test module `crates/piperine-transpile/tests/compile/descriptor_check.rs`
**Executor**: Opus (the descriptor check)

**Done when**:

- [x] `port_difference_is_e0373_naming_the_port`, `direction_difference_is_e0373`, `listed_param_difference_is_e0373`, `reaction_without_irreversible_is_e0373`, `continuous_port_is_e0373` and `good_descriptor_passes` pass, one fixture device each (Run transpile-compile)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-transpile --test compile`
**Commit**: `feat(transpile): check a foreign descriptor against its interface`

---

#### T32: Bind external modules

**What**: `ExternalLibraries` opens each distinct resolved path once per `Transpiler::compile`; `Compiled::bind` takes, for a body with `external`, the device type from it after `DescriptorCheck`; the printer skips external bodies; the cache key gains nothing.
**Where**: `crates/piperine-transpile/src/compiled.rs`
**Depends on**: T28, T29, T31
**Requirement**: EXT-01, EXT-02
**Touches**: `piperine-transpile` (`compiled.rs`, `transpiler.rs`, `print.rs`); test module `crates/piperine-transpile/tests/compile/external_library.rs`
**Executor**: Opus (the loading and binding)

**Done when**:

- [x] `external_instance_binds_to_the_library_device` and `one_library_opens_once_for_two_instances` pass (Run transpile-compile)
- [x] The golden and print targets of `piperine-transpile` are unchanged
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-transpile`
**Commit**: `feat(transpile): bind external modules from their libraries`

---

#### T33: Verify phase 5

**What**: An Opus agent that wrote none of T27 to T32 judges C2 to C7, C11 (plan half), C12, C14 and the transpile half of C57, tries libraries nobody named (a symlink, a file that changes between hash and copy, two paths to one file), checks the `unsafe` of `load/external.rs` against `load.rs`, and writes `verification-phases.md`, section "Phase 5".
**Where**: `.specs/features/mcu-cosim/verification-phases.md`
**Depends on**: T27, T28, T29, T30, T31, T32
**Requirement**: EXT-02 to EXT-07, EXT-11, EXT-12, EXT-14
**Touches**: none outside `.specs/`
**Executor**: Opus (verifier)

**Done when**:

- [ ] Every finding is closed by a commit, or none is open
- [ ] Lanes A1 and A2 merge into `feature/mcu-cosim`

**Tests**: review
**Gate**: full - Run plan-shape, Run plan-circuit, Run transpile-compile
**Commit**: `docs(specs): verify mcu-cosim phase 5`

---

### Phase 6: Session, records, CLI, Part III text, `GAPS.md`

#### T34: `Session` opens a cosim design

**What**: `Session::bind` maps `TranspileError::External` to the coded failure the language's diagnostics use (code, message, source position of the `extern` line), not `Failure::Backend`; a design with the good fixture device runs a transient through `Session`.
**Where**: `crates/piperine-api/src/session.rs`
**Depends on**: T32 (phase 5)
**Requirement**: EXT-01, EXT-04
**Touches**: `piperine-api` (dev-dependency `piperine-mcu-fixtures`); test module `crates/piperine-api/tests/session/cosim.rs`
**Executor**: Sonnet

**Done when**:

- [x] `library_opens_when_the_session_opens` and `open_failure_is_a_coded_failure_at_the_extern_line` pass (Run api-cosim)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-api --test session`
**Commit**: `feat(api): open a session over an extern cosim design`

---

#### T35: `ExternalRecords`

**What**: Decode the records of an extern device by its descriptor's layout (a `TEXT` field to `ApiRecordField::Text`, cut at the first zero), on the stream `<instance path>.serial`, at the commit's time; a commit due after the stop time delivers nothing.
**Where**: `crates/piperine-api/src/record.rs`
**Depends on**: T34 (and T8, phase 2)
**Requirement**: SER-01, SER-04
**Touches**: `piperine-api` (`record.rs`, `recorder.rs`); test module `crates/piperine-api/tests/records/extern_records.rs`
**Executor**: Sonnet

**Done when**:

- [x] `serial_line_is_a_text_record_at_its_time` passes with the fixture device's stream (Run api-records)
- [x] Gate passes; the existing records tests are unchanged

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-api --test records`
**Commit**: `feat(api): decode extern records by their descriptor layout`

---

#### T36: The CLI shows cosim records

**What**: `piperine run` over a cosim design runs it as `Session` does and prints each serial record as its time and its text.
**Where**: `crates/piperine-cli/src/render/record.rs`
**Depends on**: T35
**Requirement**: EXT-13, SER-03
**Touches**: `piperine-cli` (dev-dependency `piperine-mcu-fixtures`); test module `crates/piperine-cli/tests/commands/cosim.rs`
**Executor**: Sonnet

**Done when**:

- [x] `run_shows_the_records_of_a_cosim_design` passes with the fixture device (Run cli-commands)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-cli --test commands`
**Commit**: `feat(cli): print the text records of a cosim design`

---

#### T37: Part III text for loading and matching

**What**: Write the design §6.1 amendments of §8.5.9 (several models and no `model` is `E0372` naming them), §8.5.10 (what "match" means for `"cosim"`; a listed param's default is passed), the `"cosim"` row (every reaction `IRREVERSIBLE`, else `E0373`) and the errors table (`E0372`, `E0373` reported when the host opens the design), each marked **PARA REVISÃO**; delete the rows of `E0372` and `E0373` from `code_owners.tsv` if the guard now finds them raised, else re-own them to `mcu-cosim`'s `"cosim"` half and keep `"osdi"` with `foreign-models`.
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T34
**Requirement**: DOC-02
**Touches**: `docs/spec/part_iii_structure.md`, `crates/piperine-language/tests/support/code_owners.tsv`
**Executor**: Sonnet

**Done when**:

- [x] The four amendments are in place with their marks; C60's Part III half passes
- [x] `cargo test -p piperine-language --test spec_structure` and `cargo test -p piperine-repository-guards --test documentation` pass

**Tests**: integration (the spec-text guards)
**Gate**: quick - `cargo test -p piperine-language --test spec_structure && cargo test -p piperine-repository-guards --test documentation`
**Commit**: `docs(spec): how a cosim library is opened and matched`

---

#### T38: `GAPS.md` L33 names only `"osdi"`

**What**: L33 becomes "`extern "osdi"` modules", owner `foreign-models`; the coverage line of Part III §8.4–§8.5 and the "Foreign models" row are updated; no new row.
**Where**: `GAPS.md`
**Depends on**: T34
**Requirement**: DOC-01
**Touches**: `GAPS.md`
**Executor**: Sonnet

**Done when**:

- [x] C59 passes
- [x] `cargo test -p piperine-repository-guards --test documentation` passes

**Tests**: integration (the documentation guard)
**Gate**: quick - `cargo test -p piperine-repository-guards --test documentation`
**Commit**: `docs(gaps): l33 keeps only extern osdi`

---

#### T39: Verify phase 6

**What**: An Opus agent that wrote none of T34 to T38 judges C1 (Session half), C4 (Session half), C13, C50, C52, C59 and the Part III half of C60, reads the amended text against the code that now runs, and writes `verification-phases.md`, section "Phase 6".
**Where**: `.specs/features/mcu-cosim/verification-phases.md`
**Depends on**: T34, T35, T36, T37, T38
**Requirement**: EXT-01, EXT-04, EXT-13, SER-01, SER-03, DOC-01, DOC-02
**Touches**: none outside `.specs/`
**Executor**: Opus (verifier)

**Done when**:

- [ ] Every finding is closed by a commit, or none is open

**Tests**: review
**Gate**: full - Run api-cosim, Run api-records, Run cli-commands
**Commit**: `docs(specs): verify mcu-cosim phase 6`

---

### Phase 7: `std::mcu` and the test firmwares

#### T40: The test firmwares

**What**: Add to `piperine-mcu-fixtures` one example library per test firmware, each `impl Firmware` exported through `Firmware::export()`: `blink` (toggle a pin every 1 ms by `delay`), `reader` (read a pin, an ADC and print the reads), `pwm`, `serial`, `flex`, `dac`, `panic` (panics in `loop_once`), `spin` (`loop {}`), `abort` (built with `panic = "abort"`); and one firmware generic over the `embedded-hal` traits that also compiles against a mock of them. The crate gains the dependency `piperine-mcu` and its `DOCUMENTED_ARROWS` row.
**Where**: `crates/piperine-mcu-fixtures/Cargo.toml`
**Depends on**: T25 (phase 4), T11 (phase 2)
**Requirement**: FW-02
**Touches**: `crates/piperine-mcu-fixtures/` (examples, `src/`), `crates/piperine-repository-guards/tests/boundaries/dependency_graph.rs`
**Executor**: Sonnet

**Done when**:

- [x] The unit tests `every_firmware_library_builds` and `generic_firmware_runs_against_the_mock` pass (the second drives the generic firmware with a mock of the `embedded-hal` traits and reads what it did)
- [x] Every target of `piperine-repository-guards` passes
- [x] Gate passes

**Tests**: unit (the `rlib`'s own unit tests; the firmwares are exercised by T41, T42 and phase 8)
**Gate**: quick - `cargo test -p piperine-mcu-fixtures --lib && cargo test -p piperine-repository-guards`
**Commit**: `test(mcu): the test firmwares as fixture libraries`

---

#### T41: `std::mcu`: `McuIo`, the pads and the pulls

**What**: New `crates/piperine-language/std/mcu.msl`, read only when a path names it (D2): `McuIo` (design §4.1), `McuDrive`, the private `McuPad` nature, `GenericMcu<F: Fn(McuIo)>` with its ports, params and `where` clauses (PIN-01, PIN-02), the GPIO pads through `Bidir` and the switched pulls (PIN-03 to PIN-06, PIN-12); its `EMBEDDED` row. A form the language refuses while writing it (risk R5) is fixed in this task or the sixteen pads are unrolled; nothing is deferred.
**Where**: `crates/piperine-language/std/mcu.msl`
**Depends on**: T40 (and T34, phase 6)
**Requirement**: FW-02, PIN-01, PIN-02, PIN-03, PIN-04, PIN-05, PIN-06, PIN-12
**Touches**: `piperine-language` (`std/mcu.msl`, `pom/standard_library.rs`); test modules `crates/piperine-language/tests/std/mcu.rs` and `crates/piperine-api/tests/session/generic_mcu.rs`
**Executor**: Opus (risk R5, resolved nets of pads, the byte codes)

**Done when**:

- [x] `generic_mcu_has_the_ports_and_firmware_param` and `generic_mcu_params_and_where_clauses` pass (Run lang-std)
- [x] `firmware_library_binds_as_mcu_io`, `driven_gpio_is_vdd_or_zero_behind_ron`, `released_gpio_draws_only_its_pull`, `pull_up_and_down_are_rpull_to_vdd_and_vss`, `gpio_read_thresholds_with_hysteresis_and_x_is_unknown` and `flex_pin_switches_at_the_call_instant` pass against the formulas (Run api-mcu)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-language --test std && cargo test -p piperine-api --test session`
**Commit**: `feat(std): std::mcu with the generic mcu's pads and pulls`

---

#### T42: `GenericMcu`: the ADC handshake and the DACs

**What**: The digital block that answers `adc_request[k]` with `adc_code[k] = round(clamp(v(adc[k], vss) / vref, 0, 1) · (2^adc_bits − 1))` and the echo on `adc_reply[k]`; the DAC sources `c / (2^dac_bits − 1) · vref` relative to `vss` behind `rdac`, moving in `tr` (design §4.3).
**Where**: `crates/piperine-language/std/mcu.msl`
**Depends on**: T41
**Requirement**: SYNC-08, PIN-07, PIN-08
**Touches**: `piperine-language` (`std/mcu.msl`); test module `crates/piperine-api/tests/session/generic_mcu.rs`
**Executor**: Opus (the handshake microsteps and the accepted solution)

**Done when**:

- [x] `adc_code_follows_the_quantize_formula` (below 0, inside, above `vref`), `adc_read_returns_the_code_of_the_accepted_solution`, `adc_read_and_edge_at_one_instant_follow_the_microstep` and `dac_is_a_source_behind_rdac` pass (Run api-mcu)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-api --test session`
**Commit**: `feat(std): the generic mcu's adc handshake and dac sources`

---

#### T43: Part VII §22.14 `std::mcu`

**What**: Write the new §22.14 of design §6.1: `McuIo`, `GenericMcu`, its params and the formulas of PIN-03 to PIN-11, outside the prelude and read when a path names it (§22 rule 6), marked **PARA REVISÃO**; add it to `docs/spec/index.md`.
**Where**: `docs/spec/part_vii_stdlib.md`
**Depends on**: T42
**Requirement**: DOC-02
**Touches**: `docs/spec/part_vii_stdlib.md`, `docs/spec/index.md`
**Executor**: Sonnet

**Done when**:

- [x] §22.14 is in place with its mark; C60's Part VII half passes
- [x] `cargo test -p piperine-language --test spec_structure` and `cargo test -p piperine-repository-guards --test documentation` pass

**Tests**: integration (the spec-text guards)
**Gate**: quick - `cargo test -p piperine-language --test spec_structure && cargo test -p piperine-repository-guards --test documentation`
**Commit**: `docs(spec): std::mcu, the generic mcu`

---

#### T44: Verify phase 7

**What**: An Opus agent that wrote none of T40 to T43 judges C16, C30, C38 to C45, C49, C66 and the Part VII half of C60, recomputes each formula by hand at values nobody named (a `vss` above ground, risk R4; `adc_bits` 1 and 16), and writes `verification-phases.md`, section "Phase 7".
**Where**: `.specs/features/mcu-cosim/verification-phases.md`
**Depends on**: T40, T41, T42, T43
**Requirement**: FW-02, SYNC-08, PIN-01 to PIN-08, PIN-12, DOC-02
**Touches**: none outside `.specs/`
**Executor**: Opus (verifier)

**Done when**:

- [ ] Every finding is closed by a commit, or none is open

**Tests**: review
**Gate**: full - Run lang-std, Run api-mcu
**Commit**: `docs(specs): verify mcu-cosim phase 7`

---

### Phase 8: End to end, failures, guards

#### T45: Firmware failures through `Session`

**What**: Through `Session`, one design per failure: the `panic` firmware fails the analysis with the instance path, the firmware time and the message; the `spin` firmware trips the watchdog (a short `watchdog`) naming the instance and the last firmware time; the `abort` library faults at `create`; the stale-revision fixture is `E0372` naming both revisions; a host `set` of a core param is `E0803`.
**Where**: `crates/piperine-api/tests/session/cosim.rs`
**Depends on**: T40 (phase 7)
**Requirement**: FAIL-01, FAIL-02, FAIL-03, FAIL-04, FAIL-05
**Touches**: `piperine-api` tests only
**Executor**: Sonnet

**Done when**:

- [x] `firmware_panic_fails_with_path_time_and_message`, `spinning_firmware_trips_the_watchdog`, `abort_build_faults_at_create`, `stale_abi_revision_is_e0372_naming_both` and `host_set_of_a_core_param_is_e0803` pass (Run api-cosim)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-api --test session`
**Commit**: `test(api): every firmware failure stops the run by name`

---

#### T46: End to end through `Session`

**What**: Root integrated module: the `reader` firmware (`InputReport`: GPIO 0 toggled, GPIO 1 and ADC 0 read) on a `GenericMcu` in a 10 ms transient (a pin toggled every 1 ms, a pin fed by a pulse source, an ADC on a divider, the reads printed): edges at exact ticks, the expected levels and codes, the serial records at their instants, none after the stop time; two runs compare equal byte for byte.
**Where**: `tests/integrated/mcu_cosim.rs`
**Depends on**: T42 (phase 7)
**Requirement**: FW-03, SYNC-11, SER-04
**Touches**: root package tests (`tests/integrated/main.rs`, dev-dependency `piperine-mcu-fixtures`)
**Executor**: Sonnet

**Done when**:

- [x] `firmware_runs_through_session`, `two_runs_are_bit_identical` and `record_after_stop_time_is_not_delivered` pass (Run integrated)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine --test integrated`
**Commit**: `test(integrated): a firmware runs with its circuit end to end`

---

#### T47: End to end through the CLI

**What**: `piperine run` over the design of T46 shows its waveforms' records and prints each serial line as its time and its text.
**Where**: `crates/piperine-cli/tests/commands/cosim.rs`
**Depends on**: T42 (phase 7)
**Requirement**: EXT-13, SER-03
**Touches**: `piperine-cli` tests only
**Executor**: Sonnet

**Done when**:

- [x] `run_prints_serial_time_and_text` passes (Run cli-commands)
- [x] Gate passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-cli --test commands`
**Commit**: `test(cli): piperine run prints a firmware's serial lines`

---

#### T48: The dependency guards of `piperine-mcu`

**What**: Guards: `piperine-mcu` depends on `piperine-abi` (optional, feature `simulator`) and `embedded-hal` only, and on `embedded-hal` alone without `simulator`; no crate of the core depends on `piperine-mcu`; `piperine-mcu-fixtures` is a dev-dependency only.
**Where**: `crates/piperine-repository-guards/tests/boundaries/crate_boundaries.rs`
**Depends on**: T13 (phase 3), T40 (phase 7)
**Requirement**: FW-06, DOC-04
**Touches**: `piperine-repository-guards`
**Executor**: Sonnet

**Done when**:

- [x] `piperine_mcu_depends_on_the_abi_and_embedded_hal_only`, `piperine_mcu_without_simulator_depends_on_embedded_hal_alone` and `no_core_crate_depends_on_piperine_mcu` pass (Run guards-boundaries)
- [x] Every target of `piperine-repository-guards` passes

**Tests**: integration
**Gate**: quick - `cargo test -p piperine-repository-guards`
**Commit**: `test(guards): hold the dependencies of piperine-mcu`

---

#### T49: Verify phase 8

**What**: An Opus agent that wrote none of T45 to T48 judges C13, C17, C20, C33, C52 to C58 and C62, runs the end-to-end design with a firmware nobody named (two `GenericMcu` on one library, a PWM into an RC read back by an ADC), and writes `verification-phases.md`, section "Phase 8".
**Where**: `.specs/features/mcu-cosim/verification-phases.md`
**Depends on**: T45, T46, T47, T48
**Requirement**: FW-03, FW-06, SYNC-11, SER-03, SER-04, FAIL-01 to FAIL-05, DOC-04
**Touches**: none outside `.specs/`
**Executor**: Opus (verifier)

**Done when**:

- [ ] Every finding is closed by a commit, or none is open
- [ ] The phase's lanes merge into `feature/mcu-cosim`

**Tests**: review
**Gate**: full - Run api-cosim, Run integrated, Run cli-commands, Run guards-boundaries
**Commit**: `docs(specs): verify mcu-cosim phase 8`

---

### Phase 9: Documents of record reviewed; the feature Verifier

#### T50: Republish the Spec and ABI artifacts; the user's review

**Moved to `mcu-toolkit`** (user, 2026-12-21: "Eu não acho que precisa dos artifacts... O std::mcu vai ser bem alterado até o final... Coloca na feature lá na frente"). The **PARA REVISÃO** marks of this feature stay in the text until `mcu-toolkit` reviews them; this task is not run here, and T51 depends on T49 instead.

**What**: Rebuild and republish the Spec and ABI Claude artifacts (the generator and slugs of the memory "Docs artifact slugs"), give the user the links and the list of **PARA REVISÃO** amendments, and after the user's review remove the marks the user accepts; a change the user asks for is a commit of this task, and its code follow-up a new task of this phase.
**Where**: `docs/spec/part_iii_structure.md`
**Depends on**: T6, T10, T37, T43 (earlier phases)
**Requirement**: DOC-02, DOC-03
**Touches**: `docs/spec/part_iii_structure.md`, `docs/spec/part_vii_stdlib.md`, `docs/abi/part_i_packaging.md`, `docs/abi/part_iv_conformance.md`; the two artifacts
**Executor**: Sonnet (the user reviews)

**Done when**:

- [ ] Both artifacts are republished at the branch's text and the user has reviewed them
- [ ] No **PARA REVISÃO** mark of this feature remains; `cargo test -p piperine-repository-guards --test documentation` passes

**Tests**: review (the user)
**Gate**: quick - `cargo test -p piperine-language --test spec_structure && cargo test -p piperine-repository-guards --test documentation`
**Commit**: `docs(spec): the mcu-cosim amendments, reviewed`

---

#### T51: Proofs and the feature Verifier

**What**: Run `check_proofs.py mcu-cosim` at `HEAD` (writes `proofs.md`); then an Opus Verifier that wrote no task of the feature judges every check (would its test fail if the claim were false; examples nobody named; assertions looser than their criterion) in `verification.md`; every finding is closed by a commit and `check_proofs.py` runs again; `validate_verification.py mcu-cosim` exits 0.
**Where**: `.specs/features/mcu-cosim/verification.md`
**Depends on**: T49 (T50 moved to `mcu-toolkit`)
**Requirement**: every requirement of the spec
**Touches**: `.specs/features/mcu-cosim/` (`proofs.md`, `verification.md`) and the commits that close findings
**Executor**: Opus (verifier)

**Done when**:

- [x] `proofs.md` is green at `HEAD`; `validate_verification.py` exits 0

**Tests**: review
**Gate**: full - every `Run` line of this file, through `check_proofs.py`
**Commit**: `docs(specs): verify mcu-cosim`

---

### Phase 10: The merge and the full gate

#### T52: The merge (after spec-closure phase 5)

**What**: The feature's one merge task. It starts when `spec-closure` phase 5 has closed and merged into `main`. Merge `main` into `feature/mcu-cosim`, resolving the conflicts of design R8 toward spec-closure's `types/` and `elaboration/` and keeping every check of this feature; run the Build line and the targets of each crate the resolution touched.
**Where**: `crates/piperine-language/src/types/module/body.rs`
**Depends on**: T51 (phase 9)
**Requirement**: EXT-08, EXT-01
**Touches**: whatever the conflicts touch; most likely `piperine-language` (`types/`, `elaboration/`) and the shared ledgers (`code_owners.tsv`, `refusal_ledger.tsv`, `GAPS.md`)
**Executor**: Opus (merging elaboration changes under the POM rule)

**Done when**:

- [x] `main` is an ancestor of `feature/mcu-cosim`; the Build line and the touched crates' targets pass; `check_proofs.py mcu-cosim` is green at the merge (no spec-closure merge was needed: `origin/main` f826f3852 was already an ancestor of `feature/mcu-cosim`, so no merge commit)
- [x] `check_commit.py` passes on the merge message (no merge commit; nothing to check)

**Tests**: review
**Gate**: quick - the Build line and `cargo test -p <crate>` of each crate the resolution touched
**Commit**: `chore: merge main into feature/mcu-cosim after spec-closure phase 5`

---

#### T53: The full gate, once; `main` advances

**What**: The full gate of CLAUDE.md, once, in its three stages: the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace` once with ngspice on `PATH` (inside the 14G scope); the buck stage of that README. A failure is fixed by a commit and only the failed targets rerun. Then fast-forward `main` to `feature/mcu-cosim`, push both, and remove the worktree.
**Where**: `.specs/features/mcu-cosim/tasks.md`
**Depends on**: T52
**Requirement**: every requirement of the spec
**Touches**: none unless a stage fails
**Executor**: Sonnet

**Done when**:

- [x] The three stages are green; `main` equals `feature/mcu-cosim` on the remote; the worktree is removed (Build 0 warnings, 5 `--no-run` lines ok; `cargo test --workspace` 6051 passed, 0 failed; buck stage 110 passed, 0 failed)

**Tests**: review
**Gate**: build - the three stages of the full gate
**Commit**: `docs(specs): mcu-cosim passes the full gate`

---

## Checks

**C1** - A `#[link]` path resolves against the declaring source's directory and the library opens when the session opens (EXT-01, AC 1)
Proof: run lang-elab-structure | link_path_resolves_against_the_declaring_directory ... ok
Proof: run ir-model | external_body_round_trips_through_print_and_parse ... ok
Proof: run api-cosim | library_opens_when_the_session_opens ... ok

**C2** - A library of one device type binds every instance with no `model` (EXT-02, AC 2)
Proof: run transpile-compile | single_device_type_binds_without_model ... ok

**C3** - `model = "m"` binds the device type named `m` (EXT-03, AC 3)
Proof: run transpile-compile | model_names_the_device_type ... ok

**C4** - Each open failure, and a missing `#[link]`, is `E0372` naming the module, position, path and cause (EXT-04, AC 4)
Proof: run transpile-compile | each_open_failure_is_e0372_with_path_and_cause ... ok
Proof: run lang-elab-structure | missing_link_is_e0372 ... ok
Proof: run api-cosim | open_failure_is_a_coded_failure_at_the_extern_line ... ok

**C5** - A port that differs in number, order, layout, count or direction is `E0373` naming the first one (EXT-05, AC 5)
Proof: run plan-shape | mcu_io_interface_shape ... ok
Proof: run transpile-compile | port_difference_is_e0373_naming_the_port ... ok
Proof: run transpile-compile | direction_difference_is_e0373 ... ok

**C6** - A listed param missing from the descriptor or of another layout is `E0373` naming it (EXT-06, AC 6)
Proof: run transpile-compile | listed_param_difference_is_e0373 ... ok

**C7** - A reaction without `IRREVERSIBLE`, or a continuous port, is `E0373` naming it (EXT-07, AC 7)
Proof: run transpile-compile | reaction_without_irreversible_is_e0373 ... ok
Proof: run transpile-compile | continuous_port_is_e0373 ... ok

**C8** - A `"cosim"` port that is not a directed one-driver discrete carrier (or a bundle of them) is `E0374` at the port (EXT-08, AC 8)
Proof: run lang-types-modules | port_kind_outside_the_abi_is_e0374 ... ok

**C9** - An ABI string other than `"osdi"` or `"cosim"` is `E0371` at the string (EXT-09, AC 9)
Proof: run lang-pom | unknown_abi_string_is_e0371 ... ok

**C10** - An `extern "osdi"` module is `P0001` naming `extern "osdi" module`, owner `foreign-models` (EXT-10, AC 10)
Proof: run lang-refusals | extern_osdi_module_is_refused_by_name ... ok

**C11** - Every listed param reaches the device with its MSL default; an unlisted one keeps the descriptor's (EXT-11, AC 11)
Proof: run plan-circuit | every_listed_param_reaches_the_instance ... ok

**C12** - A library rebuilt on disk between two opens in one process runs its new code (EXT-12, AC 12)
Proof: run transpile-compile | rebuilt_file_loads_anew ... ok

**C13** - `piperine run` runs a cosim design and shows its records (EXT-13, AC 13)
Proof: run cli-commands | run_shows_the_records_of_a_cosim_design ... ok

**C14** - A `"cosim"` instance is never in a fused unit (EXT-14, AC 14)
Proof: run plan-circuit | cosim_instance_is_never_fused ... ok

**C15** - `Firmware::export()` returns a library of one device type `mcu` (FW-01, AC 1)
Proof: run mcu | export_returns_one_device_type ... ok

**C16** - A firmware `cdylib` loads as one device type whose ports are `McuIo`'s (FW-02, AC 2)
Proof: run api-mcu | firmware_library_binds_as_mcu_io ... ok

**C17** - `setup` runs once, then `loop_once` until the analysis ends (FW-03, AC 3)
Proof: run mcu | setup_once_then_loop_until_the_end ... ok
Proof: run integrated | firmware_runs_through_session ... ok

**C18** - The pin, delay and PWM handles implement the named `embedded-hal` traits (FW-04, AC 4)
Proof: run mcu | handles_implement_the_embedded_hal_traits ... ok

**C19** - The analog traits compile in a `no_std` build with no `piperine-abi` (FW-05, AC 5)
Proof: run mcu-nostd | Finished

**C20** - Without `simulator`, `piperine-mcu` depends on `embedded-hal` alone (FW-06, AC 6)
Proof: run guards-boundaries | piperine_mcu_without_simulator_depends_on_embedded_hal_alone ... ok

**C21** - `writeln!(serial, ...)` prints one line (FW-07, AC 7)
Proof: run mcu | writeln_prints_one_line ... ok

**C22** - Taking a missing or already-taken channel panics naming it (FW-08, AC 8)
Proof: run mcu | taking_a_channel_twice_or_out_of_range_panics_naming_it ... ok

**C23** - Firmware time is integer ticks of the resolution, starting at 0 (SYNC-01, AC 1)
Proof: run mcu | firmware_time_starts_at_zero_in_resolution_ticks ... ok

**C24** - A call at `t` acts at `t` and returns at `t + call_cost`, rounded up (SYNC-02, AC 2)
Proof: run mcu | a_call_acts_at_t_and_returns_at_t_plus_call_cost ... ok

**C25** - `delay(d)` at `t` returns at `t + d`, rounded up, with no other cost (SYNC-03, AC 3)
Proof: run mcu | delay_returns_at_t_plus_d_rounded_up ... ok

**C26** - The next `loop_once` starts `loop_cost` after the last returns (SYNC-04, AC 4)
Proof: run mcu | next_loop_starts_at_loop_cost_after_return ... ok

**C27** - A cost under one tick faults the run at the start naming the param and the resolution (SYNC-05, AC 5)
Proof: run mcu | cost_under_one_tick_faults_naming_param_and_resolution ... ok

**C28** - An output written at `t` is seen by the circuit at `t`, ahead of the solver (SYNC-06, AC 6)
Proof: run mcu | an_output_lands_at_its_firmware_time_ahead_of_the_solver ... ok

**C29** - A digital read at `t` returns the pad's level at `t`, after the solver reached `t` (SYNC-07, AC 7)
Proof: run mcu | digital_read_sees_the_level_of_its_microstep ... ok

**C30** - An ADC read at `t` returns the code of the accepted solution at `t` (SYNC-08, AC 8)
Proof: run api-mcu | adc_read_returns_the_code_of_the_accepted_solution ... ok

**C31** - Without reads the firmware runs ahead of the solver by at most `lookahead` (SYNC-09, AC 9)
Proof: run mcu | run_ahead_is_bounded_by_lookahead ... ok

**C32** - The firmware thread runs only inside a reaction of its core (SYNC-10, AC 10)
Proof: run mcu | firmware_runs_only_between_resume_and_yield ... ok

**C33** - Two runs of one design, library and settings give equal waveforms and records, bit for bit (SYNC-11, AC 11)
Proof: run integrated | two_runs_are_bit_identical ... ok

**C34** - Each transient restarts the firmware from `setup` with a new state (SYNC-12, AC 12)
Proof: run mcu | each_transient_restarts_from_setup ... ok

**C35** - Outside a transient the core holds its initial outputs (SYNC-13, AC 13)
Proof: run mcu | non_transient_analysis_holds_initial_outputs ... ok

**C36** - The core's reaction carries `IRREVERSIBLE` (SYNC-14, AC 14)
Proof: run mcu | run_reaction_is_irreversible ... ok

**C37** - A new analysis on the core or the end of the session stops and joins the firmware thread of the earlier run (SYNC-15 as amended by A4, AC 15)
Proof: run mcu | stop_unwinds_and_joins_the_thread ... ok
Proof: run mcu | a_new_analysis_or_the_end_of_the_session_stops_and_joins_the_earlier_thread ... ok

**C38** - `GenericMcu` has the ports `gpio[16]`, `adc[4]`, `dac[2]`, `vdd`, `vss` and the param `firmware` (PIN-01, AC 1)
Proof: run lang-std | generic_mcu_has_the_ports_and_firmware_param ... ok

**C39** - `GenericMcu` has the nine params with their defaults and the `where` clauses refuse bits outside 1 to 16 and non-positive resistances (PIN-02, AC 2)
Proof: run lang-std | generic_mcu_params_and_where_clauses ... ok

**C40** - A driven GPIO is `v(vdd)` or 0 behind `ron` (PIN-03, AC 3)
Proof: run api-mcu | driven_gpio_is_vdd_or_zero_behind_ron ... ok

**C41** - A released GPIO draws no current but its pull (PIN-04, AC 4)
Proof: run api-mcu | released_gpio_draws_only_its_pull ... ok

**C42** - A pull up (down) is `rpull` to `vdd` (`vss`) (PIN-05, AC 5)
Proof: run api-mcu | pull_up_and_down_are_rpull_to_vdd_and_vss ... ok

**C43** - A GPIO read thresholds with `vth` and `hyst`, and X or Z reads `PinError::Unknown` (PIN-06, AC 6)
Proof: run api-mcu | gpio_read_thresholds_with_hysteresis_and_x_is_unknown ... ok
Proof: run mcu | unknown_level_reads_as_pin_error_unknown ... ok

**C44** - The ADC code is `round(clamp(v(adc[k], vss) / vref, 0, 1) · (2^adc_bits − 1))` (PIN-07, AC 7)
Proof: run api-mcu | adc_code_follows_the_quantize_formula ... ok

**C45** - A DAC code `c` is a source of `c / (2^dac_bits − 1) · vref` behind `rdac`, moving in `tr` (PIN-08, AC 8)
Proof: run api-mcu | dac_is_a_source_behind_rdac ... ok

**C46** - A DAC code above range returns `AnalogChannelError::OutOfRange` and changes nothing (PIN-09, AC 9)
Proof: run mcu | dac_code_above_range_is_out_of_range_and_changes_nothing ... ok

**C47** - A PWM pin goes high at `t + k/f` and low at `t + (k + u/max)/f`, rounded to ticks, until the next write (PIN-10, AC 10)
Proof: run mcu | edges_at_k_over_f_and_duty_until_next_write ... ok
Proof: run mcu | pwm_edges_are_committed_up_to_the_next_wake ... ok

**C48** - Duty 0 or full holds a level with no edges (PIN-11, AC 11)
Proof: run mcu | duty_zero_or_full_holds_a_level ... ok

**C49** - A `FlexPin` mode change acts at the call's instant (PIN-12, AC 12)
Proof: run api-mcu | flex_pin_switches_at_the_call_instant ... ok

**C50** - A line written at `t` is one record at `t` on `<core path>.serial` with `text` the line without `\n` (SER-01, AC 1)
Proof: run api-records | serial_line_is_a_text_record_at_its_time ... ok

**C51** - A line over 256 bytes is consecutive records of 256 bytes at one `t`, split at a character boundary (SER-02, AC 2)
Proof: run mcu | long_line_splits_into_256_byte_records_at_char_boundary ... ok

**C52** - The CLI prints each serial record as its time and its text (SER-03, AC 3)
Proof: run cli-commands | run_prints_serial_time_and_text ... ok

**C53** - A record due after the stop time is not delivered (SER-04, AC 4)
Proof: run integrated | record_after_stop_time_is_not_delivered ... ok

**C54** - A firmware panic fails the analysis with the instance path, the firmware time and the message (FAIL-01, AC 1)
Proof: run api-cosim | firmware_panic_fails_with_path_time_and_message ... ok

**C55** - No HAL call within `watchdog` wall seconds fails the analysis naming the instance and the last firmware time (FAIL-02, AC 2)
Proof: run api-cosim | spinning_firmware_trips_the_watchdog ... ok

**C56** - A `panic = "abort"` library faults at `create` saying why (FAIL-03, AC 3)
Proof: run api-cosim | abort_build_faults_at_create ... ok

**C57** - A library of another ABI revision is `E0372` naming both revisions (FAIL-04, AC 4)
Proof: run api-cosim | stale_abi_revision_is_e0372_naming_both ... ok
Proof: run abi-contract | revision_is_held_to_the_abi_sources ... ok

**C58** - A host `set` of a core param during a run is `E0803` (FAIL-05, AC 5)
Proof: run api-cosim | host_set_of_a_core_param_is_e0803 ... ok

**C59** - `GAPS.md` L33 names only `extern "osdi"` modules (DOC-01, AC 1)
Proof: grep -Eq '^\| L33 \| .extern "osdi". modules' GAPS.md && ! grep -Eq '^\| L33 \|.*cosim' GAPS.md

**C60** - `docs/spec/` holds the amendments of design §6.1: the `"cosim"` row's `IRREVERSIBLE` rule and §22.14 `std::mcu` (DOC-02, AC 2)
Proof: grep -q 'IRREVERSIBLE' docs/spec/part_iii_structure.md && grep -q '22.14' docs/spec/part_vii_stdlib.md && grep -q 'GenericMcu' docs/spec/part_vii_stdlib.md

**C61** - `docs/abi/` states the `TEXT` leaf (§1.6) and the revision rule (§11) (DOC-03, AC 3)
Proof: grep -q 'TEXT' docs/abi/part_i_packaging.md && grep -q 'piperine-abi r' docs/abi/part_iv_conformance.md

**C62** - The guards hold `piperine-mcu` to `piperine-abi` and `embedded-hal`, and no core crate depends on it (DOC-04, AC 4)
Proof: run guards-boundaries | piperine_mcu_depends_on_the_abi_and_embedded_hal_only ... ok
Proof: run guards-boundaries | no_core_crate_depends_on_piperine_mcu ... ok

**C63** - Two instances on one library run their own threads and their own `Firmware` values (edge case 1)
Proof: run mcu | two_instances_run_their_own_threads ... ok

**C64** - A `setup` with no HAL call starts `loop_once` at `loop_cost` (edge case 2)
Proof: run mcu | setup_without_hal_call_starts_loop_at_loop_cost ... ok

**C65** - A plain write after a PWM on one pin wins from its instant on (edge case 3)
Proof: run mcu | later_plain_write_wins_from_its_instant ... ok

**C66** - An ADC read and a digital edge at one instant are ordered by microstep (edge case 4)
Proof: run api-mcu | adc_read_and_edge_at_one_instant_follow_the_microstep ... ok

**C67** - A cost, `lookahead` or `watchdog` not finite or not positive faults `create` naming the param (edge case 5)
Proof: run mcu | non_finite_or_non_positive_param_faults_naming_it ... ok

**C68** - A resolution with no exact 64-bit ratio of ticks per ms, µs or ns faults the run at the start naming the unit and the resolution (SYNC-16)
Proof: run mcu | a_resolution_with_no_exact_ratio_faults_naming_the_unit ... ok

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** none
**Dispatched:** none
**Walked:** none - the feature has no screen; each story's Independent Test is a test of `## Checks`

---

## Phase Execution Map

Phases close in dependency order; the waves of "Lanes" run phases at once in separate worktrees, at most three
heavy lanes.

```
Wave 1:  Phase 1 (lane A)  |  Phase 2 (lane C)  |  Phase 3 (lane B)
Wave 2:  Phase 5 (lanes A1, A2)  |  Phase 4 (lane B)
Wave 3:  Phase 6 (lane A)  |  Phase 7 first task (lane B)
Wave 4:  Phase 7 rest (lane A)
Wave 5:  Phase 8 (lanes A, B, C)
Wave 6:  Phase 9, then Phase 10 (one lane; the merge waits for spec-closure phase 5)
```

**First tasks to launch (wave 1):** T1, T2, T3, T4 (lane A, Sonnet; T3 Opus); T8, T9 (lane C, Sonnet); T13
(lane B, Sonnet). Each lane runs its tasks in order inside its worktree.
