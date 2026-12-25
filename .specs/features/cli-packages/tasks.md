# CLI Packages and Outputs Tasks

## Execution Protocol (MANDATORY - do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the per-task cycle, check_proofs, the Verifier and the gates, with the one change the user fixed (below): lanes write without cargo and one lane builds.

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/cli-packages/design.md`
**Spec**: `.specs/features/cli-packages/spec.md`
**Status**: Draft - the first spec was approved 2026-11-18; its refinement of 2026-12-24 (A1 to A19), this breakdown and the questions P1 to P10 wait for the user. The user's standing instruction of 2026-12-24 lets the orchestrator start the writing lanes on the defaults.
**Base**: `all-join` 7d89d69d7, the branch that becomes `main`
**Worktree**: `/home/keslarek/Git/piperine-cli-packages`, branch `feature/cli-packages`, cut from the branch that holds this plan. `CARGO_TARGET_DIR=/var/tmp/target-cli-packages CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, `PIPERINE_CACHE_DIR=/var/tmp/piperine-cache-cli-packages`, every cargo run as `/var/tmp/spec-closure/lane-rules.md` writes it (`nice`, `systemd-run --user --scope`, `-j 4`, `--test-threads=3`).

**Build**: `cargo build --workspace --all-targets 2>&1 | tee /dev/stderr | (! grep -qE '^(warning|error)')`; `cargo test -p piperine-repository-guards --test suite`
**Run project**: `cargo test -p piperine-project --test project`
**Run apilib**: `cargo test -p piperine-api --lib`
**Run apisession**: `cargo test -p piperine-api --test session packages::`
**Run apirecords**: `cargo test -p piperine-api --test records raw_files::`
**Run apihost**: `cargo test -p piperine-api --test host batch_keys::`
**Run clilib**: `cargo test -p piperine-cli --lib`
**Run cli**: `cargo test -p piperine-cli --test commands`
**Run twins**: `cargo test -p piperine-cli --test twins`
**Run book**: `cargo test -p piperine --test book`
**Run clibook**: `cargo test -p piperine-cli --test book`

## Execution model

- **Sonnet implements, Opus the delicate tasks (marked), Opus verifies.** After three failed verifications of one task, Opus takes it over. Fable writes the two Book tasks (the user's rule for the Book) and nothing else.
- **Opus implements 4 of the 47 tasks**: T12, T13, T14 (the resolver: which commit a build uses and when the lockfile is written) and T25 (the oracle that reads ngspice's output).
- **Phase 1 is one lane, serial commits, and builds once, at T8.** It owns every line two lanes would both edit: the dependencies, the `mod` and `pub use` lines, the clap rows and `Invocation`, the run-key tables, `Locate`, the calls in `run.rs`, `batch.rs` and `info.rs`, the Python keyword table, and one skeleton per new file (the type, its doc comments, the design's signatures, each body a refusal by name). No lane of phase 2 opens before T8 is green but for the one test T8 names.
- **Phase 2 is 8 lanes with disjoint files. A lane writes its whole batch and runs no cargo.** Its worktree is `/home/keslarek/Git/piperine-cli-packages-<lane>`, its branch `cli-packages/<lane>`, cut from T8's head. It may run `piperine check` with the binary `/var/tmp/trunk-check/piperine`, `ngspice` on its own files, and `git` on repositories it makes under `/var/tmp`. It replaces bodies in its own files and adds private items there. **A signature of `design.md` is not changed by a lane: a lane that needs another shape stops and reports.**
- **Phase 3 is the one merge and build lane.** Verifiers and fix rounds come after the build.
- **The full gate runs once**, in T46.
- **Rules every lane brief carries** (with `/var/tmp/spec-closure/lane-rules.md`): no `git stash`, no `reset --hard`, no force-push; never kill a process the lane did not start, never a parent PID; no new test target (the plan of `target_plan.tsv` stays: tests are modules of `project`, `commands`, `session`, `records`, `host` and `twins`); no tolerance added or changed; no free function, no macro, a doc comment on every item, no `unwrap` or `expect` on a path the user's input reaches; a file outside the lane's list is not edited: the lane stops and reports. **A test says what the spec says, never what the code under it happens to do; no test reaches the network.**

**Tasks an answer changes.** P1 other than `toml_edit`: T1, T9, T10 (a splice by spans; the signatures of `ManifestEdit` stay). P2 other than the own rasterizer: T1, T26 to T30. P3: T21, T25. P4: T21, T23. P5: T5, T12, T13. P6: T16. P7: T10. P9: T36 to T38. P10: T33, T34.

---

## Test Coverage Matrix

> From `CLAUDE.md` (zero warnings; a target lives in the crate it exercises; every target opens with `//!`; never weaken an assertion; a re-pin is exact), `crates/piperine-repository-guards/data/target_plan.tsv` (no new target) and the tests of today: `tests/project/` over packages in temporary directories and local bare repositories, `tests/commands/` over the real binary as a child process, inline `#[cfg(test)]` for a renderer's bytes.

| Code layer | Required test type | Coverage expectation | Location pattern | Run command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Manifest edit, resolver policies, dependency tree | integration | every criterion of CLP-01 to CLP-05 that is a rule, both sides; every listed edge case | `crates/piperine-project/tests/project/{manifest_edit,policies,tree}.rs` | `Run project` |
| Run keys and their rules | unit | each rule, accepted and refused, with the span and the message | inline in `crates/piperine-api/src/request.rs` | `Run apilib` |
| Raw plot and its two forms | unit | each row of the design's table of analyses, each kind of cell, the bytes of both forms | inline in `crates/piperine-api/src/raw_file.rs` | `Run apilib` |
| Package operations of the api; a session's raw plot; the batch refusal | integration | each rule of design §2, the failure paths with both files compared | `crates/piperine-api/tests/{session/packages,records/raw_files,host/batch_keys}.rs` | `Run apisession`, `Run apirecords`, `Run apihost` |
| Command tree | unit | each row, flag and usage error | inline in `crates/piperine-cli/src/cli.rs` | `Run clilib` |
| Renderers and line readers (`Raster`, `BitmapFont`, `PngPlot`, `TextPlot`, `ReplLine`, `ExternalPrograms`) | unit | the bytes or the text, for stated inputs | inline in their files | `Run clilib` |
| Commands | e2e (child process) | every criterion's happy path, every listed edge case, every failure with its exit code | `crates/piperine-cli/tests/commands/{packages,reproducible,raw,plot_png,plot_terminal,external,repl}.rs` | `Run cli` |
| Raw file against ngspice | e2e against ngspice | every vector of the seven twins, both forms | `crates/piperine-cli/tests/twins.rs` | `Run twins` |
| Book | listing tests | each listing held to the binary | `tests/book/`, `crates/piperine-cli/tests/book.rs` | `Run book`, `Run clibook` |
| The Python host's keyword table and surface table | none in cargo: `pytest` of the installed package, run in T41 | the two gate files | `crates/piperine-python/tests/{test_request_keys,test_host_surface}.py` | T41 |
| Manifests, specs, findings, `GAPS.md` | none | the build and the guards read them | - | the Build line |

## Gate Check Commands

| Gate | When | Commands |
| ---- | ---- | -------- |
| lane | each task of phase 2 | no cargo. `check_commit.py --message` before each commit; what the lane can try with `ngspice`, `git` and the trunk binary |
| phase | T1 to T8 (one build, at T8), T39 to T44 | the Build line, then the Run lines of the targets the phase touched |
| full | T46, once | the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace`; the buck stage of that README; `check_proofs.py cli-packages`; `validate_verification.py cli-packages` |

---

## Execution Plan

### Phase 1: The contract (one lane, serial commits, builds at T8)

Everything two lanes would otherwise both edit. After T8 no lane edits those files.

```
T1 -> T2
T2 -> T3
T3 -> T4
T4 -> T5
T5 -> T6
T6 -> T7
T7 -> T8
```

### Phase 2: The lanes (8, parallel, no cargo)

Each lane starts from T8's head. Tasks of one lane are written in number order by one agent.

```
T9 -> T10
T12 -> T13
T13 -> T14
T15 -> T16
T16 -> T17
T17 -> T18
T18 -> T19
T19 -> T20
T21 -> T22
T22 -> T23
T23 -> T24
T24 -> T25
T26 -> T27
T27 -> T28
T28 -> T29
T29 -> T30
T31 -> T32
T33 -> T34
T34 -> T35
T36 -> T37
T37 -> T38
```

| Lane | Tasks | Files (only this lane edits them after T8) |
| ---- | ----- | ------------------------------------------ |
| manifest | T9 to T11 | `crates/piperine-project/src/{manifest_edit,dependency_tree}.rs`, `crates/piperine-project/tests/project/{manifest_edit,tree}.rs` |
| resolution | T12 to T14 | `crates/piperine-project/src/{resolver,lockfile,git}.rs`, `crates/piperine-project/tests/project/policies.rs` |
| packages | T15 to T20 | `crates/piperine-api/src/packages.rs`, `crates/piperine-api/tests/session/packages.rs`, `crates/piperine-cli/src/commands/{add,remove,tree,update}.rs`, `crates/piperine-cli/tests/commands/{packages,reproducible}.rs` |
| raw | T21 to T25 | `crates/piperine-api/src/{raw_file.rs,batch/request.rs}`, `crates/piperine-api/tests/{records/raw_files,host/batch_keys}.rs`, `crates/piperine-cli/tests/{commands/raw.rs,twins.rs}`, `crates/piperine-cli/tests/projects/raw_runs/` |
| png | T26 to T30 | `crates/piperine-cli/src/render/{png,raster,bitmap_font}.rs`, `crates/piperine-cli/tests/commands/plot_png.rs` |
| terminal | T31, T32 | `crates/piperine-cli/src/render/text_plot.rs`, `crates/piperine-cli/tests/commands/plot_terminal.rs` |
| external | T33 to T35 | `crates/piperine-cli/src/commands/{external,list}.rs`, `crates/piperine-cli/tests/commands/external.rs` |
| repl | T36 to T38 | `crates/piperine-cli/src/commands/{repl,repl_line}.rs`, `crates/piperine-cli/tests/commands/repl.rs` |

Each lane also owns `.specs/features/cli-packages/findings/<lane>.md`: what it decided where the plan was open (under "PARA REVISÃO"), what it could not write, each fault it found with a minimal case. A helper a test needs goes in the lane's own test module: `tests/commands/{process,project_directories}.rs` and `tests/project/support.rs` are read, not edited.

If fewer agents than lanes are at hand, the order of worth is: resolution, packages, raw, manifest, repl, external, terminal, png. The `packages` lane writes against the signatures of `manifest` and `resolution`, not their code: the three can run at once.

**Merge order in T39**: any; no two lanes edit one file.

### Phase 3: Merge and build (one lane)

The first cargo run since T8.

```
T39 -> T40
T40 -> T41
```

### Phase 4: Defects (after the build, at most three lanes)

The size of this phase is known only after T40; its tasks are split there from `findings/build.md`, one per red test or group of one cause, each with a build lane of its own crate. An Opus verifier judges each lane of phase 2 here, against its criteria and with mutations, before the documents.

### Phase 5: Documents

After the behaviour is final.

```
T42 -> T43
T43 -> T44
```

### Phase 6: Verification and close

Opus verifies; the full gate runs once; the Book goes to the user.

```
T45 -> T46
T46 -> T47
```

---

## Task Breakdown

### Phase 1: The contract

#### T1: The three dependencies

**What**: Add `toml_edit = { version = "0.25.21", default-features = false, features = ["parse", "display"] }` to `piperine-project`, and `flate2 = "1.1.11"` and `crc32fast = "1.5.6"` to `piperine-cli`, each with a comment line that says what it is for. Write `baseline.md`: the head, the licence of each (read from the crate's `Cargo.toml` in `~/.cargo/registry/src`), that each `.crate` file and the versions `toml_edit` asks for are in `~/.cargo/registry/cache`, and the names of this plan checked against the tree (a name that moved since 7d89d69d7 is corrected in `tasks.md` and reported). `Cargo.lock` is not edited by hand: T8 resolves it with `--offline`.

**Where**: `crates/piperine-project/Cargo.toml`
**Also touches**: `crates/piperine-cli/Cargo.toml`, `.specs/features/cli-packages/baseline.md`
**Depends on**: None
**Requirement**: CLP-01, CLP-08 (design, Tech Decisions; P1, P2)
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] three dependency lines, each with its reason
- [ ] `baseline.md` names the licence and the registry file of each crate

**Tests**: none: manifests (matrix row "Manifests, specs")
**Gate**: phase

**Commit**: `build(project): the dependencies of cli-packages`

---
#### T2: `piperine-project`: options, lock changes and skeletons

**What**: In `resolver.rs`: `LockUpdate`, the three fields of `ResolverOptions` (no `Copy`), `PackageGraph::lock_changes` (empty for now), and today's behaviour kept: `LockUpdate::All` does what `update: true` did, `Keep` what `false` did; `locked`, `offline` and `Package(_)` are refused by name (`E0176`/`E0172` text "not built yet (cli-packages T12 to T14)"). In `lockfile.rs`: `LockChange` and the skeleton of `Lockfile::changes`. In `git.rs`: the skeleton of `GitCheckout::holds`. New files `manifest_edit.rs` and `dependency_tree.rs`: the types and signatures of the design, bodies refusing by name. `lib.rs`: the `mod` and `pub use` lines and the `//!` list. `tests/project/main.rs`: `mod manifest_edit; mod policies; mod tree;`, each file created with its `//!` line only. The literals `ResolverOptions { update: true }` of `tests/project/lock.rs` become `ResolverOptions { update: LockUpdate::All, ..ResolverOptions::default() }`: the call is rewritten, no assertion moves.

**Where**: `crates/piperine-project/src/resolver.rs`
**Also touches**: `crates/piperine-project/src/{lib,lockfile,git,manifest_edit,dependency_tree}.rs`, `crates/piperine-project/tests/project/{main,lock,manifest_edit,policies,tree}.rs`
**Depends on**: T1
**Requirement**: CLP-01 to CLP-05 (design §1)
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every signature of design §1 is in the tree with its doc comment
- [ ] no existing assertion of `tests/project/` changed
- [ ] each skeleton body is a refusal that names its task

**Tests**: integration: the existing tests of `tests/project/` pass unchanged
**Gate**: phase

**Commit**: `feat(project): the options and types of the package commands`

---
#### T3: Run keys `raw` and `raw_format`, and the plot's target

**What**: Everything design §2 lists under "Run keys": `RawFormat` (`request/raw_format.rs`), `PlotTarget` (`request/plot_target.rs`), the fields of `RunSpec`, `Keys` and `RequestOverrides`, `RUN_KEYS` (48), the three `match`es by key, the merge of the flags, `RunSpec::plot_target`, and the four rules of `rules.rs` (`raw` refused for `tf`, `pz`, `sens`, `sp`; `raw_format` read and refused alone; `plot` read by `PlotTarget::read`). Complete, with its tests in `request.rs`: this task leaves no skeleton. The existing test that reads `plot = "out/step.svg"` stays as it is.

**Where**: `crates/piperine-api/src/request.rs`
**Also touches**: `crates/piperine-api/src/request/{overrides,rules,run_table,raw_format,plot_target}.rs`, `crates/piperine-api/src/lib.rs` (the `pub use` of `PlotTarget`, `RawFormat`)
**Depends on**: T2
**Requirement**: CLP-06 AC 3; CLP-07 AC 4; CLP-08 AC 3
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `raw_is_refused_for_tf_pz_sens_and_sp`, `raw_format_is_binary_or_ascii`, `raw_format_needs_raw`, `a_plot_path_is_svg_png_or_the_terminal`, `a_plot_of_another_extension_is_refused` in `request.rs`
- [ ] each refusal is a `P0010` at the key's span, the message naming the key
- [ ] the unknown-key message lists 48 keys

**Tests**: unit, inline in `request.rs`: every rule, both sides
**Gate**: phase

**Commit**: `feat(api): the run keys raw and raw_format, and the target of a plot`

---
#### T4: `piperine-api`: the resolution of a project and skeletons

**What**: `Resolution` and `Project::{discover_with, at_with, file_with}`, complete (the old three call them with the default). New files `packages.rs` and `raw_file.rs`: the types and signatures of design §2, bodies refusing by name; `lib.rs`: `pub mod packages; pub mod raw_file;`, the `pub use` lines (`Packages`, `AddedDependency`, `Resolution`, `RawPlot`, `RawVariable`, `RawKind`, `RawDate`, and the re-exports of `piperine-project`) and the `//!` list. `tests/session/main.rs`: `mod packages;`; `tests/records/main.rs`: `mod raw_files;`; each file created with its `//!` line only.

**Where**: `crates/piperine-api/src/project.rs`
**Also touches**: `crates/piperine-api/src/{lib,packages,raw_file}.rs`, `crates/piperine-api/tests/session/{main,packages}.rs`, `crates/piperine-api/tests/records/{main,raw_files}.rs`
**Depends on**: T3
**Requirement**: CLP-05; design §2
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `Project::at(dir)` and `Project::at_with(dir, Resolution::default())` give the same project
- [ ] every signature of design §2 is in the tree with its doc comment

**Tests**: integration: `tests/session/project.rs` passes unchanged
**Gate**: phase

**Commit**: `feat(api): a project resolved under --locked and --offline`

---
#### T5: The command tree

**What**: Everything design §3 lists under "The command tree": the five rows of `COMMANDS`, `--locked` and `--offline` beside `--project`, `--raw` and `--raw-format` on `run`, `--plot`'s help, the root's `--list` and external subcommands, the variants of `Invocation` with `resolution` on every variant that has `project`, `Invocation::name`, the usage errors of `add`, `Cli::execute`'s arms, `CliExit::Code(i32)`, `Locate::package(dir, resolution)` and `Locate::root`, and `resolution` threaded through every existing command struct (`check`, `build`, `run`, `test`, `clean`, `fmt`, `info`, `batch`) to `Project::*_with`. New files `commands/{add,remove,tree,update,external,list,repl,repl_line}.rs`: the structs and signatures of the design, `execute` refusing by name with exit 1. `commands.rs`: the `mod` lines and the `//!` list. The tests of `cli.rs` are re-pinned exactly: the command names gain the five (and `every_command_is_built` runs them), the flag list gains `raw`, `raw-format`, `locked`, `offline`, the full `RequestOverrides` literal gains its two fields; `help_lists_exactly_the_commands` of `tests/commands/usage.rs` gains the five names, and no other test of that file is edited. Read `clap_builder-4.6.0` in the registry for external subcommands before writing.

**Where**: `crates/piperine-cli/src/cli.rs`
**Also touches**: `crates/piperine-cli/src/{exit,commands}.rs`, `crates/piperine-cli/src/commands/*.rs`, `crates/piperine-cli/tests/commands/usage.rs`
**Depends on**: T4
**Requirement**: CLP-01 AC 4; CLP-05 AC 1; CLP-09; CLP-10 AC 1; CLP-12
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests in `cli.rs`: `the_package_commands_parse`, `add_takes_one_source_and_at_most_one_reference`, `locked_and_offline_go_where_project_goes`, `an_unknown_command_is_an_external_one`, `list_needs_no_command`, `raw_and_raw_format_reach_the_request`
- [ ] a command line that parsed before parses to the same invocation, `resolution` at its default
- [ ] `piperine` with no argument still prints the help; `piperine --frobnicate` is still exit 2

**Tests**: unit, inline in `cli.rs`: each new row, flag and usage error
**Gate**: phase

**Commit**: `feat(cli): the commands and flags of cli-packages in the tree`

---
#### T6: The outputs wired

**What**: `render/plot_output.rs` complete (`PlotOutput::write`: SVG as today, PNG through `PngPlot`, the terminal through `TextPlot`). New files `render/{png,raster,bitmap_font,text_plot}.rs`: the types and signatures of the design, bodies refusing by name. `render.rs`: the `mod` lines and the `//!` list. `commands/run.rs`: `write_result` calls `PlotOutput` with `spec.plot_target()` and writes the raw file after it; `attempt` streams the CSV only when neither `plot` nor `raw` is asked. `commands/batch.rs`: `plot` calls `PlotOutput`. `commands/info.rs`: the seven tables extracted as `pub(crate) fn write_tables(metadata: &Metadata, out: &mut dyn Write) -> io::Result<()>`, `attempt` calling it. `tests/commands/main.rs`: `mod packages; mod reproducible; mod raw; mod plot_png; mod plot_terminal; mod external; mod repl;`, each file created with its `//!` line only.

**Where**: `crates/piperine-cli/src/render/plot_output.rs`
**Also touches**: `crates/piperine-cli/src/render.rs`, `crates/piperine-cli/src/render/{png,raster,bitmap_font,text_plot}.rs`, `crates/piperine-cli/src/commands/{run,batch,info}.rs`, `crates/piperine-cli/tests/commands/main.rs` and its seven new modules
**Depends on**: T5
**Requirement**: CLP-06 AC 1; CLP-08 AC 4, AC 5
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `piperine run step --plot out.svg` in `examples/rc` writes the bytes it wrote before (the existing tests of `tests/commands/run.rs` pass unchanged)
- [ ] `piperine info` prints what it printed (the existing tests of `tests/commands/info.rs` pass unchanged)
- [ ] each file a lane owns exists with its `//!` line

**Tests**: e2e: the existing tests of `tests/commands/{run,info,batches}.rs` pass unchanged
**Gate**: phase

**Commit**: `feat(cli): one place writes a plot, and a run writes its raw file`

---
#### T7: The Python host names the two keys

**What**: `raw` and `raw_format` join `"csv" | "records" | "plot" | "all_checks"` in `KeywordOverrides`: command-line keys, refused with the existing message. If `crates/piperine-python/src/` builds a `RequestOverrides` or reads a `RunSpec` field by field, the two fields are added there. The message of `command_line_only` is not changed.

**Where**: `crates/piperine-python/src/request.rs`
**Also touches**: nothing else
**Depends on**: T6
**Requirement**: design, Integration Points
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `grep -n '"raw"' crates/piperine-python/src/request.rs` shows the two keys in the command-line arm

**Tests**: none here: the crate is outside `default-members`; its gate is T41
**Gate**: phase

**Commit**: `feat(python): raw and raw_format are command-line keys`

---
#### T8: The contract builds

**What**: The first build: `cargo build --workspace --all-targets --offline` (it resolves `Cargo.lock`; the diff of the lock is three additions or moves in the `toml` family and no other line), zero warnings, then the Run lines `project`, `apilib`, `clilib` and `cli`. Expected red, and only these two: `every_command_is_built` (the five skeleton commands say "not built yet") and the `frobnicate` case of `usage::an_unknown_command_or_flag_exits_2` (the skeleton of the external command exits 1). Anything else red is fixed here. If the `toml` family's move breaks a manifest, lock or request test, pin `toml_edit = "=0.22.27"` and report (design, Risks). Write the head the lanes cut from in `tasks.md`'s Handoff.

**Where**: `Cargo.lock`
**Also touches**: what the build needs in the files of T1 to T7
**Depends on**: T7
**Requirement**: all (the contract)
**Lane**: contract
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the Build line is green
- [ ] `git diff --stat` of `Cargo.lock` is reported in the Handoff
- [ ] the only red tests are the two named

**Tests**: the Run lines `project`, `apilib`, `clilib`, `cli`
**Gate**: phase

**Commit**: `build: the contract of cli-packages compiles`

---

### Phase 2: The lanes

#### T9: `ManifestEdit`: open, add, write, restore

**What**: `open`, `dependencies`, `add`, `text`, `write` and `restore` of design §1, over `toml_edit::DocumentMut`. The entry is one inline table on one line, the last of `[dependencies]`; a manifest with no such table gains it after its last table. After an `add`, `ProjectManifest::parse(text)` reads the entry back as the `ManifestSource` given.

**Where**: `crates/piperine-project/src/manifest_edit.rs`
**Also touches**: `crates/piperine-project/tests/project/manifest_edit.rs`
**Depends on**: T8
**Requirement**: CLP-01 AC 1, 2, 3, 7
**Lane**: manifest
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `add_writes_a_path_entry_the_reader_reads_back`, `add_writes_each_git_reference`, `add_of_a_present_name_is_refused_and_changes_nothing`, `add_keeps_every_other_byte`, `add_makes_the_table_when_there_is_none`, `restore_writes_the_first_bytes_back`
- [ ] the manifest of `add_keeps_every_other_byte` has comments above, inside and after `[dependencies]`, a `[run.x]` table after it, and CRLF on one line; every byte outside the new line is equal

**Tests**: integration, in `tests/project/manifest_edit.rs`
**Gate**: lane

**Commit**: `feat(project): a manifest gains a dependency and keeps its bytes`

---
#### T10: `ManifestEdit`: remove

**What**: `remove` of design §1: the entry and the comment lines directly above it go; the header stays (A16); `Absent` carries the names in order. Also an entry written as its own table `[dependencies.<name>]`.

**Where**: `crates/piperine-project/src/manifest_edit.rs`
**Also touches**: `crates/piperine-project/tests/project/manifest_edit.rs`
**Depends on**: T9
**Requirement**: CLP-02 AC 8, 9, 10; CLP-01 AC 7
**Lane**: manifest
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `remove_takes_the_entry_and_keeps_every_other_byte`, `remove_of_an_absent_name_lists_the_dependencies`, `remove_keeps_the_header_of_an_empty_table`, `add_then_remove_is_the_first_bytes`, `remove_takes_a_dependency_written_as_a_table`
- [ ] `add_then_remove_is_the_first_bytes` runs on the text of `examples/buck/Piperine.toml`

**Tests**: integration, in `tests/project/manifest_edit.rs`
**Gate**: lane

**Commit**: `feat(project): a manifest loses a dependency and keeps its bytes`

---
#### T11: `DependencyTree`

**What**: `DependencyTree::of` of design §1: depth first, manifest order, `repeated` on a package listed before (its dependencies not listed again), the written path of a `path` dependency, the URL as written and the commit of a git one. If `CrateGraph` gives no way from a dependency name to its crate, stop and report (design §1).

**Where**: `crates/piperine-project/src/dependency_tree.rs`
**Also touches**: `crates/piperine-project/tests/project/tree.rs`
**Depends on**: T8
**Requirement**: CLP-03 AC 1
**Lane**: manifest
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `a_package_alone_is_one_line`, `dependencies_are_listed_in_manifest_order_under_their_dependent`, `a_package_reached_twice_is_marked_and_not_expanded`, `a_git_dependency_carries_its_url_and_commit`, `a_dependency_under_another_key_keeps_both_names`

**Tests**: integration, in `tests/project/tree.rs`, on packages made in a temporary directory (the helpers of `tests/project/support.rs`)
**Gate**: lane

**Commit**: `feat(project): the tree of a resolved project`

---
#### T12: `LockChange`, and `--locked`

**What**: `Lockfile::changes`, `PackageGraph::lock_changes` filled, and rule 2 of design §1: a git dependency with no recorded commit fails before any fetch; a lockfile that would change after the walk fails and is not written; `locked` with an update fails. Rule 5: with the defaults nothing changes.

**Where**: `crates/piperine-project/src/resolver.rs`
**Also touches**: `crates/piperine-project/src/lockfile.rs`, `crates/piperine-project/tests/project/policies.rs`
**Depends on**: T8
**Requirement**: CLP-05 AC 1, 5
**Lane**: resolution
**Executor**: **Opus implements** (delicate: this decides which commit a build uses and when the lockfile is written; a wrong branch is silent); another Opus verifies

**Done when**:
- [ ] tests `changes_are_the_added_the_removed_and_the_moved`, `locked_refuses_a_dependency_the_lockfile_lacks`, `locked_refuses_a_stale_entry_and_writes_nothing`, `locked_refuses_a_missing_lockfile_when_a_git_dependency_needs_one`, `locked_passes_when_the_lockfile_is_exact`, `locked_passes_a_project_without_git_dependencies`
- [ ] each refusal is `E0176`, names the dependency, and leaves the lockfile's bytes (or its absence) as they were
- [ ] in `locked_refuses_a_dependency_the_lockfile_lacks` the repository directory under `target/deps` does not exist afterwards: nothing was fetched
- [ ] the tests of `tests/project/lock.rs` and `git.rs` are not edited

**Tests**: integration, in `tests/project/policies.rs`, on local bare repositories
**Gate**: lane

**Commit**: `feat(project): a locked resolution never writes the lockfile`

---
#### T13: `--offline`

**What**: `GitCheckout::holds` and rule 3 of design §1 in `ResolverWalk::checkout`: a locked commit checked out is used; one the cached repository holds is checked out locally; any other is `E0172` naming the dependency and the commit; an unlocked source is `E0172`. No path reaches a fetch of the URL.

**Where**: `crates/piperine-project/src/resolver.rs`
**Also touches**: `crates/piperine-project/src/git.rs`, `crates/piperine-project/tests/project/policies.rs`
**Depends on**: T12
**Requirement**: CLP-05 AC 2, 3, 4
**Lane**: resolution
**Executor**: **Opus implements** (delicate: this decides which commit a build uses and when the lockfile is written; a wrong branch is silent); another Opus verifies

**Done when**:
- [ ] tests `offline_uses_a_checked_out_commit_with_the_repository_gone`, `offline_checks_out_a_commit_the_cached_repository_holds`, `offline_refuses_a_commit_that_is_not_cached`, `offline_refuses_a_dependency_the_lockfile_lacks`, `offline_and_locked_resolve_a_filled_cache`
- [ ] in the first test the bare repository the URL names is deleted before the offline resolve, and it succeeds
- [ ] `offline_refuses_a_commit_that_is_not_cached` removes `target` first (the state after `piperine clean`), and the message holds the dependency's name and the 40 digits

**Tests**: integration, in `tests/project/policies.rs`
**Gate**: lane

**Commit**: `feat(project): an offline resolution fetches nothing`

---
#### T14: The update of one package

**What**: Rule 1 of design §1: `LockUpdate::Package(name)` leaves out the recorded commits of the lockfile's packages of that name and keeps every other; `lock_changes` reports the move.

**Where**: `crates/piperine-project/src/resolver.rs`
**Also touches**: `crates/piperine-project/tests/project/policies.rs`
**Depends on**: T13
**Requirement**: CLP-03 AC 2, 3, 4; CLP-04 AC 5
**Lane**: resolution
**Executor**: **Opus implements** (delicate: this decides which commit a build uses and when the lockfile is written; a wrong branch is silent); another Opus verifies

**Done when**:
- [ ] tests `update_of_one_package_moves_it_and_keeps_the_others`, `update_reports_each_commit_that_moved`, `update_with_nothing_new_changes_no_byte_and_reports_nothing`, `update_leaves_a_rev_where_it_is`, `update_follows_a_tag_that_moved`
- [ ] the first test has two git dependencies with a new commit each; after the update of one, the other's entry is byte-identical

**Tests**: integration, in `tests/project/policies.rs`
**Gate**: lane

**Commit**: `feat(project): an update of one locked package`

---
#### T15: `Packages`: the four operations

**What**: `root`, `add`, `remove`, `update`, `tree` of design §2 with its rules: the default name of a path and of a git dependency, the `P0010` of a present, an absent and an unlocked name with their lists, the restore of the manifest when the resolution fails.

**Where**: `crates/piperine-api/src/packages.rs`
**Also touches**: `crates/piperine-api/tests/session/packages.rs`
**Depends on**: T8
**Requirement**: CLP-01 AC 2, 3, 5, 6; CLP-02 AC 9; CLP-03 AC 3
**Lane**: packages
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `add_names_a_path_dependency_by_its_package`, `add_names_a_git_dependency_by_its_url`, `add_of_a_present_name_is_p0010`, `a_failed_resolution_restores_the_manifest_and_leaves_the_lockfile`, `add_of_a_path_without_a_manifest_is_the_resolvers_error`, `remove_of_an_absent_name_lists_the_dependencies`, `update_of_an_unlocked_name_lists_the_locked_packages`, `root_outside_a_package_is_e0170`
- [ ] `a_failed_resolution_restores_the_manifest_and_leaves_the_lockfile` compares both files byte for byte, the lockfile holding an entry before

**Tests**: integration, in `tests/session/packages.rs`, on packages in a temporary directory
**Gate**: lane

**Commit**: `feat(api): the package operations of the command line`

---
#### T16: `piperine add`

**What**: `AddCommand::execute` of design §3: `Packages::root`, the operation, the output `added <name> (path <path>)` or `added <name> (git <url> ...)`, a `Failure` through `DiagnosticReport::write` with exit 1. The tests run the binary (`PiperineProcess`) on packages made in a temporary directory; git cases use a local bare repository, never the network.

**Where**: `crates/piperine-cli/src/commands/add.rs`
**Also touches**: `crates/piperine-cli/tests/commands/packages.rs`
**Depends on**: T15
**Requirement**: CLP-01 AC 1 to 7
**Lane**: packages
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests in `packages.rs`: `add_path_adds_resolves_and_exits_0`, `add_git_with_a_tag_writes_the_lockfile`, `add_git_with_no_reference_follows_the_default_branch`, `add_of_a_present_name_exits_1_and_changes_nothing`, `add_with_two_references_exits_2`, `add_of_a_path_without_a_manifest_exits_1_with_the_resolvers_error`, `a_failed_add_leaves_both_files_byte_identical`, `add_keeps_every_comment`, `add_outside_a_package_exits_1_naming_the_manifest`
- [ ] standard output holds only the lines of the design; a failure prints nothing on standard output

**Tests**: e2e, in `tests/commands/packages.rs`
**Gate**: lane

**Commit**: `feat(cli): piperine add`

---
#### T17: `piperine remove`

**What**: `RemoveCommand::execute` of design §3: `Packages::root`, the operation, the output `removed <name>`, a `Failure` through `DiagnosticReport::write` with exit 1. The tests run the binary (`PiperineProcess`) on packages made in a temporary directory; git cases use a local bare repository, never the network.

**Where**: `crates/piperine-cli/src/commands/remove.rs`
**Also touches**: `crates/piperine-cli/tests/commands/packages.rs`
**Depends on**: T16
**Requirement**: CLP-02 AC 8 to 10
**Lane**: packages
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests in `packages.rs`: `remove_drops_the_entry_and_its_lockfile_entries`, `remove_of_an_absent_name_exits_1_listing_the_dependencies`, `add_then_remove_leaves_the_manifest_of_the_buck_byte_identical`
- [ ] standard output holds only the lines of the design; a failure prints nothing on standard output

**Tests**: e2e, in `tests/commands/packages.rs`
**Gate**: lane

**Commit**: `feat(cli): piperine remove`

---
#### T18: `piperine tree`

**What**: `TreeCommand::execute` of design §3: `Packages::root`, the operation, the output the lines of design §3, a `Failure` through `DiagnosticReport::write` with exit 1. The tests run the binary (`PiperineProcess`) on packages made in a temporary directory; git cases use a local bare repository, never the network.

**Where**: `crates/piperine-cli/src/commands/tree.rs`
**Also touches**: `crates/piperine-cli/tests/commands/packages.rs`
**Depends on**: T17
**Requirement**: CLP-03 AC 1
**Lane**: packages
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests in `packages.rs`: `tree_prints_the_package_and_its_dependencies_indented`, `tree_marks_a_package_seen_twice`, `tree_of_a_package_without_dependencies_is_one_line`, `tree_shows_the_commit_of_a_git_dependency`
- [ ] standard output holds only the lines of the design; a failure prints nothing on standard output

**Tests**: e2e, in `tests/commands/packages.rs`
**Gate**: lane

**Commit**: `feat(cli): piperine tree`

---
#### T19: `piperine update`

**What**: `UpdateCommand::execute` of design §3: `Packages::root`, the operation, the output `updated <package> <before> -> <after>`, a `Failure` through `DiagnosticReport::write` with exit 1. The tests run the binary (`PiperineProcess`) on packages made in a temporary directory; git cases use a local bare repository, never the network.

**Where**: `crates/piperine-cli/src/commands/update.rs`
**Also touches**: `crates/piperine-cli/tests/commands/packages.rs`
**Depends on**: T18
**Requirement**: CLP-03 AC 2 to 4; CLP-04 AC 5
**Lane**: packages
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests in `packages.rs`: `update_moves_the_lockfile_to_the_new_commit_and_says_so`, `update_of_one_name_leaves_the_others`, `update_with_nothing_new_prints_nothing_and_changes_no_byte`, `update_leaves_a_rev_alone`, `update_of_an_unlocked_name_exits_1`
- [ ] standard output holds only the lines of the design; a failure prints nothing on standard output

**Tests**: e2e, in `tests/commands/packages.rs`
**Gate**: lane

**Commit**: `feat(cli): piperine update`

---
#### T20: `--locked` and `--offline` through the binary

**What**: The two switches on real commands: `check`, `build`, `run`, `test`, `info`, `tree`, `fmt`, and `add` under `--locked`. The independent test of the story: the cache filled, the URL made unreachable (the bare repository moved away), `piperine build --offline --locked` exits 0; with `target` removed it exits 1 naming the dependency.

**Where**: `crates/piperine-cli/tests/commands/reproducible.rs`
**Also touches**: nothing else
**Depends on**: T19
**Requirement**: CLP-05 AC 1 to 5; edge case A6
**Lane**: packages
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `locked_fails_each_resolving_command_when_the_lockfile_would_change` (one case per command of the list), `locked_writes_no_lockfile`, `offline_and_locked_build_from_a_filled_cache`, `offline_after_clean_fails_naming_the_dependency`, `offline_fails_a_dependency_that_is_not_locked`, `add_under_locked_fails_and_restores_the_manifest`, `without_the_switches_the_lockfile_is_written_as_before`
- [ ] each failure is exit 1 with the code `E0176` or `E0172` on standard error

**Tests**: e2e, in `tests/commands/reproducible.rs`
**Gate**: lane

**Commit**: `test(cli): locked and offline builds through the binary`

---
#### T21: `RawPlot`: a table as vectors

**What**: `RawPlot::of_table` and `RawPlot::of` of design §2: the table of the six analyses, names and kinds from the probes (A12), the pivot of an `op` table, the complex vectors of an `ac` table (A7), the cells (A9) and the `P0010` of a text leaf. Read how `Table` holds an unknown `Bit` and write the form found in `findings/raw.md`.

**Where**: `crates/piperine-api/src/raw_file.rs`
**Also touches**: `.specs/features/cli-packages/findings/raw.md`
**Depends on**: T8
**Requirement**: CLP-06 AC 1, 2, 6; CLP-07 AC 4
**Lane**: raw
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit tests `a_transient_is_time_then_one_vector_per_column`, `a_node_is_a_voltage_named_v_of_its_path`, `a_flow_is_a_current_under_its_label`, `a_discrete_net_is_notype_under_its_path`, `an_operating_point_is_one_point_of_one_variable_per_row`, `an_ac_pair_is_one_complex_vector`, `an_operating_point_variable_in_an_ac_table_is_real`, `a_bool_is_0_or_1_and_an_absent_cell_is_nan`, `a_composite_is_one_vector_per_numeric_leaf`, `a_text_leaf_is_refused_naming_the_signal`, `a_dc_sweep_is_scaled_by_its_param`, `noise_is_real_over_frequency`
- [ ] the complex value of `an_ac_pair_is_one_complex_vector` is stated in the test as numbers (mag 2, phase 90 degrees: real within 1e-15 of 0 by `f64::cos`, imaginary 2), not computed by the writer's own method

**Tests**: unit, inline in `raw_file.rs`
**Gate**: lane

**Commit**: `feat(api): a run's table as the vectors of a raw plot`

---
#### T22: `RawPlot::write` and `RawDate`

**What**: The two forms of the file exactly as design §2 lays them out, and the date. The binary values are `f64::to_le_bytes`, point by point.

**Where**: `crates/piperine-api/src/raw_file.rs`
**Also touches**: nothing else
**Depends on**: T21
**Requirement**: CLP-06 AC 1, 3
**Lane**: raw
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit tests `the_header_is_title_date_plotname_flags_counts_and_variables` (the whole header compared as one string), `the_ascii_form_writes_each_point_with_its_index`, `the_ascii_form_writes_a_complex_value_as_its_real_part_a_comma_and_its_imaginary_part`, `the_binary_form_is_little_endian_doubles_point_by_point` (the bytes compared), `nan_is_written_as_nan`, `a_name_with_a_tab_is_refused`, `the_date_is_utc_in_asctime_form` (epoch 0 is `Thu Jan  1 00:00:00 1970`; 1798082102 is checked against `date -u`)
- [ ] the same plot and date give the same bytes

**Tests**: unit, inline in `raw_file.rs`
**Gate**: lane

**Commit**: `feat(api): the text and binary forms of a raw file`

---
#### T23: `raw` is refused for a batch; a session's raw plot

**What**: `Batch::refuse_single_files` refuses `raw` for every batch, a sweep included. `tests/records/raw_files.rs`: `RawPlot::of` on sessions of `examples/rc` (`op` and `step`) and its refusal before the run.

**Where**: `crates/piperine-api/src/batch/request.rs`
**Also touches**: `crates/piperine-api/tests/records/raw_files.rs`, `crates/piperine-api/tests/host/batch_keys.rs` (two tests added at its end)
**Depends on**: T22
**Requirement**: CLP-07 AC 4; A8
**Lane**: raw
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `raw_does_not_go_with_a_sweep` and `raw_does_not_go_with_mc` in `tests/host/batch_keys.rs`; `the_raw_plot_of_a_transient_has_the_tables_rows`, `the_raw_plot_of_an_operating_point_has_one_point`, `no_raw_plot_before_the_run` in `tests/records/raw_files.rs`

**Tests**: integration, in `tests/records/raw_files.rs` and `tests/host/batch_keys.rs`
**Gate**: lane

**Commit**: `feat(api): a batch has no raw file`

---
#### T24: `--raw` through the binary

**What**: `tests/commands/raw.rs`: the key in a run table and the flag, both forms, the `wrote` line after the table, the refusals before the compile, a missing directory.

**Where**: `crates/piperine-cli/tests/commands/raw.rs`
**Also touches**: a test project under `crates/piperine-cli/tests/projects/raw_runs/` if no existing one fits
**Depends on**: T23
**Requirement**: CLP-06 AC 1, 3; CLP-07 AC 4; edge case "a raw file's directory does not exist"
**Lane**: raw
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `a_run_writes_its_raw_file_and_says_so`, `the_flag_overrides_the_run_table`, `the_ascii_form_is_text_and_the_binary_form_starts_the_same`, `raw_on_a_tf_run_exits_1_before_the_compile`, `an_unknown_raw_format_exits_1`, `raw_format_without_raw_exits_1`, `a_missing_directory_exits_1_naming_the_path`, `raw_with_csv_and_plot_writes_all_three`
- [ ] the file is compared whole except the `Date:` line (A13)

**Tests**: e2e, in `tests/commands/raw.rs`
**Gate**: lane

**Commit**: `test(cli): a run writes a raw file`

---
#### T25: ngspice loads what the seven twins wrote

**What**: In the target `twins`: for each of `BEFORE_THE_LONG_RUN`, run the twin's command with `--raw <tmp>/<name>.raw` and again with `--raw-format ascii`; write a control deck (`set numdgt=17`, `load`, `print all`, and for `ac_rc` `print real(v(...)) imag(v(...))`); run it with `piperine_parity::ngspice::Ngspice` (a missing ngspice fails, A4); read the printed columns. Binary form: each value ngspice prints, parsed as `f64`, has the bits of the value the run wrote (the writer's `RawPlot`, built in the test from the same session through `piperine-api`, is the reference; the text table is not, it has seven digits). Text form: each value agrees under the `ToleranceContract` of its domain (`DC_VOLTAGE` and its siblings, by the twin's analysis). No tolerance is written in the test.

**Where**: `crates/piperine-cli/tests/twins.rs`
**Also touches**: nothing else
**Depends on**: T24
**Requirement**: CLP-07 AC 5
**Lane**: raw
**Executor**: **Opus implements** (delicate: an oracle that parses ngspice's output loosely passes on anything; exact equality over a text channel needs care with names, order and NaN); another Opus verifies

**Done when**:
- [ ] tests `ngspice_loads_the_binary_raw_file_of_every_twin_bit_for_bit`, `ngspice_loads_the_ascii_raw_file_of_every_twin_within_its_contract`, `the_raw_oracle_fails_on_a_changed_value` (a raw file with one double changed by one bit is reported, naming the vector and the point)
- [ ] every vector of every twin is compared: the test counts them and asserts the count against the file's `No. Variables` and `No. Points`
- [ ] ngspice's lookup is case-insensitive and it sorts the vectors by name in `print all`: the oracle matches columns by name, ASCII case ignored, never by position

**Tests**: e2e against ngspice, in the target `twins`
**Gate**: lane

**Commit**: `test(cli): ngspice loads the raw file of every twin`

---
#### T26: `Raster`: a canvas

**What**: `new`, `width`, `height`, `pixel`, `line`, `rectangle` of design §3. A line of stroke `s` colours every pixel whose centre is within `s/2` of the segment; coordinates are the SVG's (a pixel's centre is at `+0.5`).

**Where**: `crates/piperine-cli/src/render/raster.rs`
**Also touches**: nothing else
**Depends on**: T8
**Requirement**: CLP-08 AC 1
**Lane**: png
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit tests `a_new_canvas_is_white`, `a_horizontal_line_colours_its_row`, `a_diagonal_line_is_connected`, `a_line_outside_the_canvas_draws_only_what_is_inside`, `a_rectangle_is_its_four_sides`

**Tests**: unit, inline in `raster.rs`
**Gate**: lane

**Commit**: `feat(cli): a canvas of pixels`

---
#### T27: `BitmapFont`

**What**: The 95 printable ASCII glyphs as a table of seven rows of five bits (`const GLYPHS: [[u8; 7]; 95]`), `glyph`, and the hollow box of any other character. Legible digits, `.`, `-`, `+`, `e`, `(`, `)` first: they are what a tick label holds.

**Where**: `crates/piperine-cli/src/render/bitmap_font.rs`
**Also touches**: nothing else
**Depends on**: T26
**Requirement**: CLP-08 AC 1
**Lane**: png
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit tests `ten_glyphs_are_their_dots` (`0`, `1`, `8`, `A`, `e`, `.`, `-`, `(`, `v`, `M`, each drawn in the test as seven strings of `#` and `.`), `every_printable_character_has_dots` (the space excepted), `no_two_characters_share_a_glyph`, `another_character_is_a_hollow_box`

**Tests**: unit, inline in `bitmap_font.rs`
**Gate**: lane

**Commit**: `feat(cli): a five by seven font as a table`

---
#### T28: `Raster::text` and `Raster::png`

**What**: Text with its anchor and the quarter turn; the PNG by hand over `flate2::write::ZlibEncoder` and `crc32fast::Hasher` (signature, `IHDR` 8-bit RGB, one `IDAT`, `IEND`).

**Where**: `crates/piperine-cli/src/render/raster.rs`
**Also touches**: nothing else
**Depends on**: T27
**Requirement**: CLP-08 AC 1
**Lane**: png
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit tests `text_starts_ends_or_centres_on_its_anchor`, `vertical_text_reads_upward`, `the_png_has_its_signature_and_three_chunks_with_right_checksums`, `the_png_inflates_to_the_canvas` (the test inflates `IDAT` with `flate2` and compares every pixel)
- [ ] a 2 by 1 canvas of one red and one white pixel is compared with the bytes of its scanline after inflation: `00 ff 00 00 ff ff ff`

**Tests**: unit, inline in `raster.rs`
**Gate**: lane

**Commit**: `feat(cli): text on the canvas, and the canvas as a PNG`

---
#### T29: `PngPlot::write`

**What**: The plot drawn as `SvgPlot::write` draws it, element for element, at the same coordinates (design §3). `svg.rs` is read, not edited; the palette's colours are written again as RGB with a test that holds them to `svg.rs`'s text.

**Where**: `crates/piperine-cli/src/render/png.rs`
**Also touches**: nothing else
**Depends on**: T28
**Requirement**: CLP-08 AC 1
**Lane**: png
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit tests `the_image_is_the_plots_size`, `the_first_point_of_a_series_is_its_colour_at_its_coordinates` (the two-signal plot of `svg.rs`'s tests: the pixel at (70, 430) is the first colour of the palette, the one at (780, 20) too), `the_panel_frame_is_drawn`, `a_lane_is_drawn_below_the_panel`, `the_palette_is_that_of_the_svg`, `the_same_plot_is_the_same_png`, `an_ac_plot_has_two_panels`

**Tests**: unit, inline in `png.rs`
**Gate**: lane

**Commit**: `feat(cli): a plot as a PNG`

---
#### T30: `--plot out.png` through the binary

**What**: `tests/commands/plot_png.rs`: the independent test of the story and the sweep's family.

**Where**: `crates/piperine-cli/tests/commands/plot_png.rs`
**Also touches**: nothing else
**Depends on**: T29
**Requirement**: CLP-08 AC 1, 3, 4, 5
**Lane**: png
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `a_png_plot_has_the_size_of_the_svg` (800 by 480 read from `IHDR`; the SVG of the same run read for its `width` and `height`), `a_png_holds_each_series_in_its_colour`, `a_sweep_draws_its_family_as_a_png`, `another_extension_exits_1_naming_plot_and_the_two`, `an_svg_plot_is_the_bytes_it_was` (against the SVG a run of the base wrote: the existing assertion of `tests/commands/run.rs` on the SVG is cited, not copied)

**Tests**: e2e, in `tests/commands/plot_png.rs`
**Gate**: lane

**Commit**: `test(cli): a run draws a PNG`

---
#### T31: `TextPlot::write`

**What**: The text plot of design §3 and A18: frame, ranges, marks, joined points, lanes, legend, the ninth series named and not drawn, 100 columns, no trailing space.

**Where**: `crates/piperine-cli/src/render/text_plot.rs`
**Also touches**: nothing else
**Depends on**: T8
**Requirement**: CLP-08 AC 2; edge case "more series than 8"
**Lane**: terminal
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit tests `a_rising_line_goes_from_the_bottom_left_to_the_top_right` (the two corner cells hold `*`), `two_series_have_two_marks_and_two_legend_lines`, `no_line_is_longer_than_100_columns_or_ends_with_a_space`, `the_ranges_are_on_the_borders`, `a_lane_is_low_then_high`, `a_ninth_series_is_named_and_not_drawn`, `an_ac_plot_is_two_frames`, `the_same_plot_is_the_same_text`
- [ ] one small plot (two series, five points, as `svg.rs`'s `two_signals`) is compared whole, as a block of text written in the test

**Tests**: unit, inline in `text_plot.rs`
**Gate**: lane

**Commit**: `feat(cli): a plot as text`

---
#### T32: `--plot -` through the binary

**What**: `tests/commands/plot_terminal.rs`: the plot after the table, after the `wrote` line with `--csv`, for a sweep, and no file named `-`.

**Where**: `crates/piperine-cli/tests/commands/plot_terminal.rs`
**Also touches**: nothing else
**Depends on**: T31
**Requirement**: CLP-08 AC 2, 4; edge case "`plot = \"-\"` with `csv`"
**Lane**: terminal
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `a_text_plot_follows_the_table`, `a_text_plot_follows_the_wrote_line_of_a_csv`, `a_text_plot_is_at_most_100_columns`, `no_file_named_dash_is_written`, `a_sweep_draws_its_family_as_text`, `the_key_in_a_run_table_draws_it_too`

**Tests**: e2e, in `tests/commands/plot_terminal.rs`
**Gate**: lane

**Commit**: `test(cli): a run draws a text plot`

---
#### T33: `ExternalPrograms` and `ExternalCommand`

**What**: `find`, `names` and `ExternalCommand::execute` of design §3: the walk of `PATH`, `PIPERINE_ROOT`, the child's exit code through `CliExit::Code`, the signal, the program that cannot start, and the unknown command as clap's own usage error (`Cli::command().error(ErrorKind::InvalidSubcommand, ..)`, printed on standard error, exit 2), its message naming the command and listing the built-in ones.

**Where**: `crates/piperine-cli/src/commands/external.rs`
**Also touches**: nothing else
**Depends on**: T8
**Requirement**: CLP-09 AC 1, 2
**Lane**: external
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit tests `find_takes_the_first_directory_that_holds_it`, `find_skips_a_file_that_is_not_executable`, `names_are_sorted_and_given_once`, `an_empty_path_finds_nothing`
- [ ] the unit tests build their `PATH` as an `OsString` of temporary directories; none reads or sets the process environment
- [ ] `usage::an_unknown_command_or_flag_exits_2` passes as it is written today: `piperine frobnicate` is exit 2, standard error starts with `error:` and holds `Usage:`, standard output is empty

**Tests**: unit, inline in `external.rs`
**Gate**: lane

**Commit**: `feat(cli): a command the binary does not have runs piperine-<name>`

---
#### T34: `piperine --list`

**What**: `ListCommand::execute` of design §3.

**Where**: `crates/piperine-cli/src/commands/list.rs`
**Also touches**: nothing else
**Depends on**: T33
**Requirement**: CLP-09 AC 3
**Lane**: external
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit test `the_built_in_commands_come_first_in_help_order`

**Tests**: unit, inline in `list.rs`
**Gate**: lane

**Commit**: `feat(cli): piperine --list`

---
#### T35: External commands through the binary

**What**: `tests/commands/external.rs`: a shell script `piperine-hello` in a temporary directory put first on the child's `PATH` (set on the `Command` of the child, never on the test process).

**Where**: `crates/piperine-cli/tests/commands/external.rs`
**Also touches**: nothing else
**Depends on**: T34
**Requirement**: CLP-09 AC 1 to 3; edge case "a built-in command and a `piperine-<name>` share a name"
**Lane**: external
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `hello_world_runs_piperine_hello_with_its_arguments`, `the_exit_code_is_the_programs`, `piperine_root_is_the_package_found_upward`, `piperine_root_is_unset_outside_a_package`, `an_unknown_command_exits_2_listing_the_built_in_ones`, `list_shows_the_built_in_commands_and_the_external_ones`, `a_built_in_command_wins_over_a_program_of_its_name` (`piperine-check` on `PATH`; `piperine check` runs the built-in), `flags_after_the_name_go_to_the_program` (`piperine hello --project x` passes `--project x` on)

**Tests**: e2e, in `tests/commands/external.rs` (Unix; the module is `#[cfg(unix)]` with the reason in its `//!`)
**Gate**: lane

**Commit**: `test(cli): external commands through the binary`

---
#### T36: `ReplLine`

**What**: `ReplLine::read` of design §3: the seven commands, the empty line and the `#` line, the split of `set` at the last `=`, `continue`'s number, and the message of a line that is none of them, listing the commands.

**Where**: `crates/piperine-cli/src/commands/repl_line.rs`
**Also touches**: nothing else
**Depends on**: T8
**Requirement**: CLP-10 AC 2 to 8
**Lane**: repl
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit tests `each_command_is_read`, `set_is_split_at_the_last_equals`, `continue_needs_a_number`, `a_command_without_its_argument_says_which`, `an_unknown_word_lists_the_commands`, `an_empty_line_and_a_comment_are_nothing`, `spaces_around_are_ignored`

**Tests**: unit, inline in `repl_line.rs`
**Gate**: lane

**Commit**: `feat(cli): the lines of the shell`

---
#### T37: `ReplShell` and `ReplCommand`

**What**: The shell of design §3: `session` over a `BufRead`, one method per command, the rows printed once, a failure reported and counted, the prompt only when asked, the exit code. Check `set`'s value kinds against `session/host_write.rs` as the design says and write what was found in `findings/repl.md`.

**Where**: `crates/piperine-cli/src/commands/repl.rs`
**Also touches**: `.specs/features/cli-packages/findings/repl.md`
**Depends on**: T36
**Requirement**: CLP-10 AC 1 to 9
**Lane**: repl
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] unit tests on `ReplShell::session` with a `Cursor` over `examples/rc` copied to a temporary directory: `a_command_before_open_is_refused_and_the_shell_goes_on`, `quit_ends_before_the_lines_after_it`, `no_prompt_is_printed_when_none_is_asked`, `a_prompt_precedes_each_read_when_asked`
- [ ] no `unwrap` or `expect` on a line of input

**Tests**: unit, inline in `repl.rs`
**Gate**: lane

**Commit**: `feat(cli): piperine repl`

---
#### T38: The REPL through the binary

**What**: `tests/commands/repl.rs`: sessions piped into `piperine repl` in a copy of `examples/rc` (the child's standard input is a pipe, so no prompt).

**Where**: `crates/piperine-cli/tests/commands/repl.rs`
**Also touches**: nothing else
**Depends on**: T37
**Requirement**: CLP-10 AC 1 to 9
**Lane**: repl
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] tests `open_run_print_quit_prints_the_header_the_table_and_the_value` (the story's independent test), `a_run_named_on_the_command_line_is_opened_first`, `set_before_run_changes_the_result` (a resistor doubled moves `out` at a fixed time to the value the closed form gives), `continue_prints_only_the_new_rows`, `run_twice_is_refused_by_the_library_and_the_shell_goes_on`, `a_failed_line_makes_the_exit_code_1`, `the_end_of_input_ends_the_shell`, `info_prints_the_tables_of_piperine_info`, `open_of_a_batch_run_is_refused`, `no_prompt_in_a_pipe`
- [ ] `info_prints_the_tables_of_piperine_info` compares with the output of `piperine info step` after its header line

**Tests**: e2e, in `tests/commands/repl.rs`
**Gate**: lane

**Commit**: `test(cli): the shell through the binary`

---

### Phase 3: Merge and build

#### T39: Merge the lanes

**What**: Merge the eight lane branches into `feature/cli-packages` with `git merge --no-ff`, in any order: no two lanes edit one file, so a conflict is a lane that left its list and is reported, not resolved by hand. Each lane's `findings/<lane>.md` comes with it.

**Where**: `.specs/features/cli-packages/findings/merge.md`
**Also touches**: whatever a merge needs; no lane file by hand
**Depends on**: T11, T14, T20, T25, T30, T32, T35, T38
**Requirement**: all
**Lane**: merge
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] eight merges, each named in `findings/merge.md` with its head
- [ ] `git diff --stat <T8>..HEAD` touches only files of the lanes table

**Tests**: none: the build is T40
**Gate**: phase

**Commit**: `docs(specs): the lanes of cli-packages merged`

---
#### T40: Build, and the feature's targets

**What**: The first cargo run since T8: the Build line, then every Run line of this file. A compile error is fixed in the file that has it (each fix a commit of its own, `fix(<crate>): ...`); a red test is listed in `findings/build.md` with its message and goes to phase 4 unless it is a one-line slip of the same task. No assertion is weakened. `every_command_is_built` is green here.

**Where**: `.specs/features/cli-packages/findings/build.md`
**Also touches**: the files the compile errors name
**Depends on**: T39
**Requirement**: all
**Lane**: merge
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] the Build line is green: zero warnings
- [ ] every Run line ran once; each red test is a row of `findings/build.md`
- [ ] no skeleton refusal ("not built yet (cli-packages") is left: `grep -rn 'not built yet (cli-packages' crates/` is empty

**Tests**: every Run line of the header
**Gate**: phase

**Commit**: `docs(specs): the first build of cli-packages`

---
#### T41: The Python surface table

**What**: One row in `host_surface.tsv` per new public item of `piperine-api` (each an `exception`: the package operations, the raw file and the plot's target belong to the command line; the Python host manages packages with the binary and plots with Matplotlib). Then, if the Python environment of the repository exists (`crates/piperine-python/.venv` or the one `README` names), `maturin develop` and `pytest tests/test_host_surface.py tests/test_request_keys.py`; if it does not, say so in `findings/python.md`: the rows are then unproven and the verification runs them.

**Where**: `crates/piperine-python/tests/host_surface.tsv`
**Also touches**: `.specs/features/cli-packages/findings/python.md`
**Depends on**: T40
**Requirement**: design, Integration Points
**Lane**: merge
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] every `pub` item T3, T4 and the lanes added to `piperine-api` has a row
- [ ] the two pytest files pass, or `findings/python.md` says they were not run and why

**Tests**: the two pytest files
**Gate**: phase

**Commit**: `test(python): the surface table names the items of cli-packages`

---

### Phase 5: Documents

#### T42: The Book: packages from the command line

**What**: In the chapter "Files, modules and packages": `piperine add` (path and git), `remove`, `tree`, `update`, `--locked` and `--offline`, each a listing with `data-cli-output` held to the binary, on a project assembled from the Book's own files; the sentence on the cache under `target/deps` and what `clean` does to it (A6). `tests/book/inventory.tsv` gains a row per listing and per claim. Didactic: the commands appear where the chapter already edits `Piperine.toml` by hand, not as a list at its end.

**Where**: `docs/book/content.html`
**Also touches**: `tests/book/{packages.rs,inventory.tsv}`, `crates/piperine-cli/tests/book.rs` if a new project name needs assembling
**Depends on**: T41
**Requirement**: CLP-11 AC 1
**Lane**: documents
**Executor**: Fable writes (the user's rule: the Book is Fable's); Opus verifies

**Done when**:
- [ ] each new listing is run by `tests/book/` and by `crates/piperine-cli/tests/book.rs`
- [ ] `cargo test -p piperine --test book` and `-p piperine-cli --test book` pass
- [ ] no git listing reaches the network: the repository is a local one the test makes

**Tests**: the Book's targets
**Gate**: phase

**Commit**: `docs(book): packages from the command line`

---
#### T43: The Book: raw files, plots, external commands and the shell

**What**: In the chapter "The command line": `raw` and `raw_format` with the first lines of a text raw file and the ngspice session that loads it; `--plot out.png` in a sentence and `--plot -` as a listing; an external command; a `repl` session. The table of run keys and the `--help` listings gain the new rows. The paragraph on `raw` says what a vector is named, that an integer wider than 53 bits is rounded, and which analyses have none.

**Where**: `docs/book/content.html`
**Also touches**: `tests/book/{cli.rs,inventory.tsv}`, `crates/piperine-cli/tests/book.rs`
**Depends on**: T42
**Requirement**: CLP-11 AC 1; CLP-12 AC 2
**Lane**: documents
**Executor**: Fable writes; Opus verifies

**Done when**:
- [ ] each new listing is held to the binary
- [ ] the ngspice session of the listing is run by its test (ngspice on `PATH`)
- [ ] the two Book targets pass

**Tests**: the Book's targets
**Gate**: phase

**Commit**: `docs(book): raw files, plots, external commands and the shell`

---
#### T44: `GAPS.md` closes H10

**What**: Remove the row H10 and its mention in the table of sections; `--help` of the binary lists the new commands (held by `tests/commands/usage.rs` since T5). `ROADMAP.md` is not edited by a lane: the line of `cli-packages` there is the orchestrator's.

**Where**: `GAPS.md`
**Also touches**: nothing else
**Depends on**: T43
**Requirement**: CLP-12 AC 2
**Lane**: documents
**Executor**: Sonnet implements, Opus verifies (Opus takes over after three failed verifications)

**Done when**:
- [ ] `grep -n 'H10' GAPS.md` is empty
- [ ] the guards of `piperine-repository-guards` that read `GAPS.md` pass (`cargo test -p piperine-repository-guards`)

**Tests**: the repository guards
**Gate**: phase

**Commit**: `docs(gaps): the command line of H10 is built`

---

### Phase 6: Verification and close

#### T45: Verification

**What**: A fresh Opus verifier, author of none of it: `check_proofs.py cli-packages` first, then for each check whether its test would fail if the claim were false (five mutations per lane, each run), examples nobody named (a manifest with a multi-line inline table; a git URL with a trailing slash; a raw file of a run with a `Logic<N>` net; a plot of one point; an external command named like a flag), and every assertion looser than its criterion. Also: no `unwrap` on input, no free function, no macro, a doc comment on every new item, no skeleton left. Findings are closed by commits; round 2 is `check_proofs.py` again.

**Where**: `.specs/features/cli-packages/verification.md`
**Also touches**: `.specs/features/cli-packages/proofs.md`, the files the findings name
**Depends on**: T44
**Requirement**: all
**Lane**: verification
**Executor**: **Opus verifies** (never an author of T1 to T44)

**Done when**:
- [ ] a row of `## Checks` judging each check
- [ ] at least 40 mutations listed, each with the test that failed
- [ ] every finding closed by a commit

**Tests**: `check_proofs.py cli-packages`
**Gate**: phase

**Commit**: `docs(specs): the verification of cli-packages`

---
#### T46: The full gate

**What**: Once: the Build line with the `--no-run` lines of `examples/buck/README.md`; `cargo test --workspace` (ngspice on `PATH`); the buck stage of that README; `validate_verification.py cli-packages`. Reruns only the targets that failed.

**Where**: `.specs/features/cli-packages/proofs.md`
**Also touches**: `.specs/features/cli-packages/{spec,tasks}.md` (the marks)
**Depends on**: T45
**Requirement**: all
**Lane**: verification
**Executor**: Opus runs it

**Done when**:
- [ ] the three stages green, none run twice
- [ ] `validate_verification.py cli-packages` exits 0

**Tests**: the full gate
**Gate**: full

**Commit**: `docs(specs): the gate of cli-packages`

---
#### T47: The Book's artifacts and the user's review

**What**: Rebuild the Book (`docs/book/build.py`), republish the Book artifact (the slugs are in the orchestrator's notes), and stop for the user's review of the two chapters before the merge. The user's answers to P1 to P10 are written in `spec.md` the turn they arrive.

**Where**: `.specs/features/cli-packages/tasks.md`
**Also touches**: nothing else
**Depends on**: T46
**Requirement**: CLP-11
**Lane**: verification
**Executor**: the orchestrator

**Done when**:
- [ ] the artifact is republished and its version is in the Handoff
- [ ] the user's review is written in the Handoff, in their words

**Tests**: none: a review
**Gate**: full

**Commit**: `docs(specs): the Book review of cli-packages`

---

## Checks

One claim per criterion. A proof `run <name>` reads one line of the output of the `Run <name>` line of the header; a proof in backticks is a command that exits 0. The test names are the ones the tasks must use.

**C1** - `add --git <url> --tag <tag>` adds the dependency, resolves it, writes the lockfile and exits 0. (CLP-01, AC 1)
Proof: run cli | test packages::add_git_with_a_tag_writes_the_lockfile ... ok

**C2** - `add --git <url>` with no reference follows the default branch. (CLP-01, AC 1; A3)
Proof: run cli | test packages::add_git_with_no_reference_follows_the_default_branch ... ok

**C3** - `add --path <dir>` names the dependency by the target's package. (CLP-01, AC 2)
Proof: run cli | test packages::add_path_adds_resolves_and_exits_0 ... ok

**C4** - `add` of a name already there exits 1 and changes nothing. (CLP-01, AC 3)
Proof: run cli | test packages::add_of_a_present_name_exits_1_and_changes_nothing ... ok

**C5** - Two references, or no single source, is exit 2. (CLP-01, AC 4)
Proof: run clilib | test cli::tests::add_takes_one_source_and_at_most_one_reference ... ok

**C6** - A path with no manifest is exit 1 with the resolver's error. (CLP-01, AC 5)
Proof: run cli | test packages::add_of_a_path_without_a_manifest_exits_1_with_the_resolvers_error ... ok

**C7** - A failed resolution leaves the manifest and the lockfile byte-identical. (CLP-01, AC 6)
Proof: run cli | test packages::a_failed_add_leaves_both_files_byte_identical ... ok

**C8** - An edit keeps every comment and every untouched line. (CLP-01, AC 7)
Proof: run project | test manifest_edit::add_keeps_every_other_byte ... ok

**C9** - `remove` takes the entry and keeps every other byte. (CLP-01, AC 7; CLP-02, AC 8)
Proof: run project | test manifest_edit::remove_takes_the_entry_and_keeps_every_other_byte ... ok

**C10** - `remove <name>` drops the dependency and its lockfile entries. (CLP-02, AC 8)
Proof: run cli | test packages::remove_drops_the_entry_and_its_lockfile_entries ... ok

**C11** - `remove` of a name that is no dependency exits 1 and lists the dependencies. (CLP-02, AC 9)
Proof: run cli | test packages::remove_of_an_absent_name_exits_1_listing_the_dependencies ... ok

**C12** - `remove` keeps the header of a table it emptied; `add` then `remove` on the buck's manifest is byte-identical. (CLP-02, AC 10; success criterion 1)
Proof: run cli | test packages::add_then_remove_leaves_the_manifest_of_the_buck_byte_identical ... ok

**C13** - `tree` prints the package, each dependency under its dependent with version and source. (CLP-03, AC 1)
Proof: run cli | test packages::tree_prints_the_package_and_its_dependencies_indented ... ok

**C14** - A package reached twice is marked `(*)` and not expanded again. (CLP-03, AC 1)
Proof: run project | test tree::a_package_reached_twice_is_marked_and_not_expanded ... ok

**C15** - `tree` of a package with no dependency is one line. (edge case)
Proof: run cli | test packages::tree_of_a_package_without_dependencies_is_one_line ... ok

**C16** - `update` moves the lockfile to the new commit and prints one line for it. (CLP-03, AC 2)
Proof: run cli | test packages::update_moves_the_lockfile_to_the_new_commit_and_says_so ... ok

**C17** - `update <name>` moves that package and leaves the others byte-identical. (CLP-03, AC 3)
Proof: run project | test policies::update_of_one_package_moves_it_and_keeps_the_others ... ok

**C18** - `update` of a name the lockfile lacks exits 1. (CLP-03, AC 3)
Proof: run cli | test packages::update_of_an_unlocked_name_exits_1 ... ok

**C19** - `update` with nothing new changes no byte and prints nothing. (CLP-03, AC 4)
Proof: run cli | test packages::update_with_nothing_new_prints_nothing_and_changes_no_byte ... ok

**C20** - A dependency pinned by `rev` stays at its commit. (CLP-04, AC 5)
Proof: run project | test policies::update_leaves_a_rev_where_it_is ... ok

**C21** - `--locked` fails a dependency the lockfile lacks, before any fetch. (CLP-05, AC 1)
Proof: run project | test policies::locked_refuses_a_dependency_the_lockfile_lacks ... ok

**C22** - `--locked` fails a lockfile that would change and writes nothing. (CLP-05, AC 1)
Proof: run project | test policies::locked_refuses_a_stale_entry_and_writes_nothing ... ok

**C23** - `--locked` fails each resolving command of the binary. (CLP-05, AC 1; A10)
Proof: run cli | test reproducible::locked_fails_each_resolving_command_when_the_lockfile_would_change ... ok

**C24** - `--offline` resolves a checked-out commit with the repository gone. (CLP-05, AC 2)
Proof: run project | test policies::offline_uses_a_checked_out_commit_with_the_repository_gone ... ok

**C25** - `--offline` fails a commit that is not cached, naming the dependency and the commit. (CLP-05, AC 3)
Proof: run project | test policies::offline_refuses_a_commit_that_is_not_cached ... ok

**C26** - `--offline` fails a dependency with no lockfile entry. (CLP-05, AC 4)
Proof: run project | test policies::offline_refuses_a_dependency_the_lockfile_lacks ... ok

**C27** - `build --offline --locked` succeeds on a filled cache with the URL unreachable. (CLP-05, AC 2; success criterion 3)
Proof: run cli | test reproducible::offline_and_locked_build_from_a_filled_cache ... ok

**C28** - After `clean`, `--offline` fails naming the dependency. (edge case; A6)
Proof: run cli | test reproducible::offline_after_clean_fails_naming_the_dependency ... ok

**C29** - Without the switches the lockfile is written as before. (CLP-05, AC 5)
Proof: run cli | test reproducible::without_the_switches_the_lockfile_is_written_as_before ... ok

**C30** - A run with `raw` writes the file and says `wrote`. (CLP-06, AC 1)
Proof: run cli | test raw::a_run_writes_its_raw_file_and_says_so ... ok

**C31** - The header is title, date, plot name, flags, counts and variables. (CLP-06, AC 1)
Proof: run apilib | test raw_file::tests::the_header_is_title_date_plotname_flags_counts_and_variables ... ok

**C32** - A node is a voltage named `v(<path>)`; a flow is a current. (CLP-06, AC 1; A12)
Proof: run apilib | test raw_file::tests::a_node_is_a_voltage_named_v_of_its_path ... ok

**C33** - An `ac` pair of magnitude and phase is one complex vector over `frequency`. (CLP-06, AC 2)
Proof: run apilib | test raw_file::tests::an_ac_pair_is_one_complex_vector ... ok

**C34** - The binary form is little-endian doubles, point by point. (CLP-06, AC 3)
Proof: run apilib | test raw_file::tests::the_binary_form_is_little_endian_doubles_point_by_point ... ok

**C35** - `raw_format` is `binary` or `ascii`, and needs `raw`. (CLP-06, AC 3)
Proof: run apilib | test request::tests::raw_format_is_binary_or_ascii ... ok

**C36** - An operating point is one point of one variable per row. (CLP-06, AC 6)
Proof: run apilib | test raw_file::tests::an_operating_point_is_one_point_of_one_variable_per_row ... ok

**C37** - `raw` on `tf`, `pz`, `sens` or `sp` is `P0010` naming the key and the analysis. (CLP-07, AC 4)
Proof: run apilib | test request::tests::raw_is_refused_for_tf_pz_sens_and_sp ... ok

**C38** - `raw` on a batch is refused. (CLP-07, AC 4; A8)
Proof: run apihost | test batch_keys::raw_does_not_go_with_a_sweep ... ok

**C39** - A text leaf is refused naming the signal. (CLP-07, AC 4; A9)
Proof: run apilib | test raw_file::tests::a_text_leaf_is_refused_naming_the_signal ... ok

**C40** - ngspice reads the binary raw file of each of the seven twins bit for bit. (CLP-07, AC 5; success criterion 2)
Proof: run twins | test ngspice_loads_the_binary_raw_file_of_every_twin_bit_for_bit ... ok

**C41** - ngspice reads the text raw file of each twin within its contract. (CLP-07, AC 5)
Proof: run twins | test ngspice_loads_the_ascii_raw_file_of_every_twin_within_its_contract ... ok

**C42** - The raw oracle fails on a value changed by one bit. (CLP-07, AC 5)
Proof: run twins | test the_raw_oracle_fails_on_a_changed_value ... ok

**C43** - A raw file whose directory does not exist is exit 1 naming the path. (edge case)
Proof: run cli | test raw::a_missing_directory_exits_1_naming_the_path ... ok

**C44** - A `.png` plot is a PNG of the SVG's size. (CLP-08, AC 1)
Proof: run cli | test plot_png::a_png_plot_has_the_size_of_the_svg ... ok

**C45** - The PNG holds each series in its colour at the SVG's coordinates. (CLP-08, AC 1)
Proof: run clilib | test render::png::tests::the_first_point_of_a_series_is_its_colour_at_its_coordinates ... ok

**C46** - `plot = "-"` draws a text plot after the table, at most 100 columns wide. (CLP-08, AC 2)
Proof: run cli | test plot_terminal::a_text_plot_is_at_most_100_columns ... ok

**C47** - A text plot follows the `wrote` line of a CSV. (edge case)
Proof: run cli | test plot_terminal::a_text_plot_follows_the_wrote_line_of_a_csv ... ok

**C48** - A ninth series is named and not drawn. (edge case)
Proof: run clilib | test render::text_plot::tests::a_ninth_series_is_named_and_not_drawn ... ok

**C49** - Another extension is `P0010` naming `plot` and the two extensions. (CLP-08, AC 3)
Proof: run apilib | test request::tests::a_plot_of_another_extension_is_refused ... ok

**C50** - A sweep draws its family in the format the path names. (CLP-08, AC 4)
Proof: run cli | test plot_png::a_sweep_draws_its_family_as_a_png ... ok

**C51** - An SVG plot is the bytes it was. (CLP-08, AC 5)
Proof: run cli | test plot_png::an_svg_plot_is_the_bytes_it_was ... ok

**C52** - `piperine hello world` runs `piperine-hello` with its arguments and exits with its code. (CLP-09, AC 1)
Proof: run cli | test external::hello_world_runs_piperine_hello_with_its_arguments ... ok

**C53** - `PIPERINE_ROOT` is the package found upward. (CLP-09, AC 1)
Proof: run cli | test external::piperine_root_is_the_package_found_upward ... ok

**C54** - An unknown command with no program is exit 2, naming it and listing the built-in commands. (CLP-09, AC 2)
Proof: run cli | test external::an_unknown_command_exits_2_listing_the_built_in_ones ... ok

**C55** - `--list` shows the built-in commands and every `piperine-*` on `PATH`. (CLP-09, AC 3)
Proof: run cli | test external::list_shows_the_built_in_commands_and_the_external_ones ... ok

**C56** - A built-in command wins over a program of its name. (edge case)
Proof: run cli | test external::a_built_in_command_wins_over_a_program_of_its_name ... ok

**C57** - `open`, `run`, `print`, `quit` print the header, the table and the value, exit 0. (CLP-10, AC 1, 2, 4, 6)
Proof: run cli | test repl::open_run_print_quit_prints_the_header_the_table_and_the_value ... ok

**C58** - A run named on the command line is opened first. (CLP-10, AC 1)
Proof: run cli | test repl::a_run_named_on_the_command_line_is_opened_first ... ok

**C59** - `set` before `run` changes the result to the closed form's value. (CLP-10, AC 3)
Proof: run cli | test repl::set_before_run_changes_the_result ... ok

**C60** - `continue <stop>` runs on and prints only the new rows. (CLP-10, AC 5)
Proof: run cli | test repl::continue_prints_only_the_new_rows ... ok

**C61** - `info` prints the tables of `piperine info`. (CLP-10, AC 7)
Proof: run cli | test repl::info_prints_the_tables_of_piperine_info ... ok

**C62** - A line that fails is reported and the shell goes on. (CLP-10, AC 8)
Proof: run cli | test repl::run_twice_is_refused_by_the_library_and_the_shell_goes_on ... ok

**C63** - A failed line makes the exit code 1; no prompt in a pipe. (CLP-10, AC 9; A19)
Proof: run cli | test repl::a_failed_line_makes_the_exit_code_1 ... ok

**C64** - `add` outside a package is exit 1 naming the missing manifest. (edge case)
Proof: run cli | test packages::add_outside_a_package_exits_1_naming_the_manifest ... ok

**C65** - The api restores the manifest and leaves the lockfile when a resolution fails. (CLP-01, AC 6)
Proof: run apisession | test packages::a_failed_resolution_restores_the_manifest_and_leaves_the_lockfile ... ok

**C66** - The raw plot of a session's operating point has one point. (CLP-06, AC 6)
Proof: run apirecords | test raw_files::the_raw_plot_of_an_operating_point_has_one_point ... ok

**C67** - The Book's listings of the package commands are what the binary prints (T42 names its tests here). (CLP-11, AC 1)
Proof: run book | test packages::the_tuner_runs_on_the_packages_the_commands_add ... ok

**C68** - The Book's listings of raw files, plots, external commands and the shell are what the binary prints (T43 names its tests here). (CLP-11, AC 1)
Proof: run clibook | test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

**C69** - `--help` lists the new commands. (CLP-12, AC 2)
Proof: run cli | test usage::help_lists_exactly_the_commands ... ok

**C70** - `GAPS.md` no longer lists H10. (CLP-12, AC 2)
Proof: `! grep -q 'H10' GAPS.md`

---

## Handoff

**Settled mid-build:** none yet.
**Dispatched:** nothing yet.
**Next step:** T1, in `/home/keslarek/Git/piperine-cli-packages` on `feature/cli-packages`. The user answers P1 to P10 of `spec.md` when back; the plan runs on the defaults meanwhile (the user's instruction of 2026-12-24: the orchestrator decides so the work does not stop).
**Note:** the `**Approved**` line of `spec.md` is of 2026-11-18, for the first text. It does not approve the refinement, and no `**Approved**` line is written here: `validate_tasks.py --execute` will ask for one.
**Lane head:** the commit `build: the contract of cli-packages compiles` of `feature/cli-packages` (the tip at the end of phase 1); the lanes cut from it.
**Built at T8:** `cargo check --all-targets` of `piperine-project`, `piperine-api`, `piperine-cli` and `piperine-repository-guards`, zero warnings; the workspace-wide build and `piperine-python` were not built. `git diff --stat` of `Cargo.lock`: 25 insertions, 6 deletions (`toml_edit` 0.25.21 new; `toml_datetime` 1.1.1 to 1.1.3, `toml_parser` 1.1.2 to 1.1.7, `toml_writer` 1.1.1 to 1.2.0; `flate2` and `crc32fast` as direct deps of `piperine-cli`; `winnow` gains `memchr`). The fallback was not needed.
**Red at T8, expected:** `cli::tests::every_command_is_built`, `usage::an_unknown_command_or_flag_exits_2`.
**Red at T8, not of this feature (for T39 to T41, or their owners):** `piperine-api --lib` `values_given_together_are_judged_together` and `a_value_of_a_leaf_wins_over_the_whole_param_and_a_whole_one_over_its_leaves` (both fail on the base sources too); `piperine-cli --test commands` `fmt_check_passes_on_every_standard_library_file` (`std/sequences.msl`), `info_prints_an_empty_opvars_table`, `info_prints_the_opvars_table_after_aliases` (the test reads the `items` and `sites` tables as `opvars` rows); guards `no_identifier_of_the_previous_contract_survives` (`Cell` in two solver tests), `proof04_ac1_feature_merges_gaps_md_list_no_row`, `the_suite_report_has_before_and_after`. `cosim::a_request_param_reaches_the_core` failed once on its 10 s wall clock under load and passed alone.
**Book review:** pending (T47).
