# Device ABI Simplification: baseline on the merged `main`

Base: `main` at `b612dab69` (code-clarity merged), this branch at `f8cda618f`, tag `device-abi-simplification-base`.
Taken 2026-12-06. Each inventory names the command that produced it.

## 1. Implementations of the device traits, by crate and file

Command: `git grep -nE 'impl(<[^>]*>)? (piperine_abi::)?(Device|Factory) for'`, counted by crate (`.specs` excluded).

| Crate | Implementations |
|---|---|
| `piperine-device-fixtures` | 131 (36 files under `src/`, one device type each, `solver_devices/` holds the solver suites' devices) |
| `piperine-abi` | 10 (`tests/thunks/{caller,factory,thunks,verify}.rs`) |
| `piperine-digital-solver` | 7 (`tests/engine/relax.rs` 4, `tests/plan/array_nets.rs` 3) |
| `piperine-transpile` | 9 (`src/print/library.rs` 1 as printed text, `tests/golden.rs` 3, `tests/golden/{capacitor,diode,isource,resistor,vsource}.rs` 1 each) |
| `piperine-analog-solver` | 1 (`tests/assembly/assembly_watch.rs`) |
| `piperine-interpreter` | 1 (`src/device.rs`) |
| total | 159 (the specification's 187 predates `code-clarity` T34, which moved the hand-written devices into the fixtures crate) |

The fixtures crate's files: `ls crates/piperine-device-fixtures/src crates/piperine-device-fixtures/src/solver_devices`.

## 2. Paths, crate names, test targets and guard tests these documents name

Command: every `crates/`, `tests/`, `docs/` path of `spec.md`, `design.md`, `tasks.md` tested with `[ -e path ]`; every `cargo test` line checked against `cargo metadata --no-deps --format-version 1` (targets) and `git grep 'fn <name>'` (tests that exist).

Corrected in this commit (tasks.md unless stated):
- `cargo test -p piperine-transpile --test abi_source` becomes `--test compile abi_source` (the test lives in `tests/compile/abi_source.rs`, target `compile`); design.md `tests/abi_source.rs` becomes `tests/compile/abi_source.rs`.
- the proof of the untouched parity paths named `crates/piperine-cli/tests/twins` (a directory that does not exist; the target is the file `twins.rs`, the corpus is `tests/e2e/twins`) names `crates/piperine-cli/tests/twins.rs`.
- `no_allow_hides_a_design_problem` is a test of the target `ownership`, not `suite`: new `**Run ownership**` line, proof C61 re-pointed.
- `instructions_list_the_kept_crates` (and its sibling `state_records_the_device_abi_decision`) live in `boundaries/workspace_shape.rs`; a merged target prints the module: `workspace_shape::` is added to the two expected lines.
- the `caller::` proofs belong to the target `thunks` (`tests/thunks/caller.rs`), not `contract`: new `**Run thunks**` line, two proofs re-pointed.
- step E names (see 4).

Targets that exist and that the `Run` lines name: `piperine-abi` `contract`, `thunks`; `piperine-analog-solver` `boundary`; `piperine-digital-solver` `boundary`; `piperine-solver` `host`; `piperine-transpile` (`analog`, `compile`, `digital`, `golden`, `print`); `piperine` `book`, `integrated`; `piperine-cli` `twins`; guards `boundaries`, `documentation`, `ownership`, `suite`, `worklists`; `piperine-parity`.
Targets a later task creates: `piperine-abi-macros` (`--lib`, `twins`, `expansion`, `--doc`), the guards target `authoring`, `piperine --test book` modules `abi` and `device_authoring` (the file `tests/book/abi.rs` exists; `device_authoring.rs` is new).

A merged target prints the module in a test's name (`workspace_shape::x`, `boundary::x`, `host_writes::x`); the expected line of a proof for a test a task writes takes the module the task puts it in, and the task that writes the test replaces the line, as the tasks' header says.

## 3. Citations of `abi.md` by crate

Command: `git grep -c 'abi\.md' -- . ':!.specs' ':!docs'`, summed by crate (lines).

| Crate | Lines citing `abi.md` |
|---|---|
| `piperine-abi` | 128 |
| `piperine-plan` | 103 |
| `piperine-transpile` | 89 |
| `piperine-digital-solver` | 86 |
| `piperine-solver` | 67 |
| `piperine-analog-solver` | 38 |
| `piperine-device-fixtures` | 37 |
| `piperine-parity` | 20 |
| `piperine-ir` | 12 |
| `piperine-language` | 11 |
| `piperine-interpreter` | 8 |
| `piperine-api` | 6 |
| `piperine-ir-fixtures` | 1 |

## 4. Step E's list minus what `code-clarity` did

Command: `git grep -lw <name> -- crates` and `git grep -E '^\s*pub(\(crate\))? (struct|enum|trait|type) <name>'` for each name.

| Name in the plan | State at the base | What step E does |
|---|---|---|
| `DiscreteSide` | `protocol/sides.rs` trait, 10 files | T66 renames it `DigitalSide` |
| its adapter | `pub(crate) struct DigitalSide` in `analyses/adapters.rs` (the name T66 wants for the trait) | T66 renames the adapter `DigitalSolverAdapter` first |
| `Boundary` | done by T134: `SideBoundary` | T68: `SideBoundary` to `DeliveredChange` |
| `Outcome`, `Advance`, `Accepted`, `Shadow` | done by T134: `SideOutcome`, `SideAdvance`, `SideAccepted`, `SideShadow` | T68 only if a noun is still missing |
| `Attempt` | still bare, `protocol/sides.rs`, 17 files | T68 |
| `Ambient` (two) | `AssemblyAmbient` (analog `device/assembly.rs`), `RunAmbient` (digital `run.rs`) | T69: `SolveEnvironment`, `InstantEnvironment` |
| owner's `Site` | `BindSite` in `circuit/bind.rs` (an enum with `Ground`) | T69: `BoundNet` (see the question reported with this baseline) |
| `piperine_solver::abi` | `crates/piperine-solver/src/abi.rs` | T70: `device_authoring` |
| `analyses/adapters.rs` | still in `analyses/` (T31 closed its deviation, did not move it) | T70 moves it to `protocol/` |
| bare `u32` of the seam | not touched | T67 |

## 5. Does `AbiSource` write sub-directories

Command: read `crates/piperine-transpile/src/abi_source.rs`. Yes: `write_to` calls `create_dir_all` on each file's parent, `FILES` already lists `raw/{calls,constants,shape,views}.rs`, and `tests/compile/abi_source.rs` compares the table with the crate's directory recursively. The risk row of design.md holds as written.

## Guards that constrain this feature (found while re-taking the names)

- `crates/piperine-repository-guards/data/target_plan.tsv` (test `suite` `target_plan::no_crate_has_more_targets_than_its_plan`): a crate holds no more integration targets than its row, "nothing raises it". The guards crate has 8 targets and the plan 8; the feature adds `authoring` (9th); `piperine-abi-macros` has no row and will hold `twins` and `expansion`.
- `crates/piperine-repository-guards/allowances/piperine-abi/free_functions.tsv` holds two kept rows (`thunk::library`, `thunk::module`).
