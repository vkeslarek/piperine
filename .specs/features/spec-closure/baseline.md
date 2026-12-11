# Spec Closure Baseline

**Commit**: `7f6a70ba2` on `feature/spec-closure` (planned at `780f8e8b8`, `main` `c4cb78069`).
**Build**: `cargo build --workspace --all-targets` finished clean at this head (no warning, no error; lane `p0a`).

## Refusal table

- 522 rows in `src/refusal/forms.rs` (Value 212, Constant 99, Analog 70, Structure 41, Digital 31, Pattern 24, Item 24, EventFunction 11, Generics 10).
- 496 `Unswept`, 26 with a `Gap(..)` owner. `the_unswept_count_only_shrinks` passes (`lang-refusals`) and `tests/support/unswept_count.txt` holds 496.

## Code owners

`tests/support/code_owners.tsv`: 9 rows (6 `foreign-models`, 3 `gradients`).

## Paths the design cites

Every repository path the design cites exists at the head. Three names the design cites are not repository files and stay as probes: `critique-v9.md` and `model-v9.md` (round files under `/var/tmp/spec-closure/rounds/`), `q1c.msl` and `f3.msl` (probe sources of the design's author; the tasks that need them, T247 onwards, write their own).

## Run lines

All 41 `Run` lines of `tasks.md` build with `--no-run` and list their tests (the build above covers every target). Only `lang-refusals` was run (green); the rest are built and listed, not run, in this lane; `lang-refusals` is the count before T2 (7).

| Run | Command | Tests |
| --- | --- | --- |
| abi-contract | `cargo test -p piperine-abi --test contract` | 41 |
| abi-thunks | `cargo test -p piperine-abi --test thunks` | 48 |
| analog-boundary | `cargo test -p piperine-analog-solver --test boundary` | 22 |
| api-analyses | `cargo test -p piperine-api --test analyses` | 27 |
| api-host | `cargo test -p piperine-api --test host` | 61 |
| api-params | `cargo test -p piperine-api --test params` | 39 |
| api-records | `cargo test -p piperine-api --test records` | 32 |
| api-session | `cargo test -p piperine-api --test session` | 79 |
| book | `cargo test -p piperine --test book` | 400 |
| cli-commands | `cargo test -p piperine-cli --test commands` | 119 |
| guards-documentation | `cargo test -p piperine-repository-guards --test documentation` | 28 |
| guards-suite | `cargo test -p piperine-repository-guards --test suite` | 41 |
| ir-model | `cargo test -p piperine-ir --test model` | 151 |
| lang-elab-analog | `cargo test -p piperine-language --test elab_analog` | 56 |
| lang-elab-digital | `cargo test -p piperine-language --test elab_digital` | 96 |
| lang-elab-structure | `cargo test -p piperine-language --test elab_structure` | 200 |
| lang-elab-values | `cargo test -p piperine-language --test elab_values` | 77 |
| lang-msl | `cargo test -p piperine-language --test msl` | 120 |
| lang-pom | `cargo test -p piperine-language --test pom` | 300 |
| lang-refusals | `cargo test -p piperine-language --test refusals` | 7 |
| lang-spec | `cargo test -p piperine-language --test spec_structure` | 31 |
| lang-std | `cargo test -p piperine-language --test std` | 93 |
| lang-types-analog | `cargo test -p piperine-language --test types_analog` | 75 |
| lang-types-carriers | `cargo test -p piperine-language --test types_carriers` | 80 |
| lang-types-generics | `cargo test -p piperine-language --test types_generics` | 88 |
| lang-types-modules | `cargo test -p piperine-language --test types_modules` | 78 |
| lang-types-patterns | `cargo test -p piperine-language --test types_patterns` | 59 |
| lang-types-values | `cargo test -p piperine-language --test types_values` | 88 |
| parity-behavior | `cargo test -p piperine-parity --test source_behavior` | 76 |
| parity-control | `cargo test -p piperine-parity --test buck_control` | 2 |
| parity-twins | `cargo test -p piperine-parity --test parity` | 65 |
| parity-values | `cargo test -p piperine-parity --test source_values` | 114 |
| plan-circuit | `cargo test -p piperine-plan --test circuit` | 37 |
| plan-shape | `cargo test -p piperine-plan --test shape` | 73 |
| project | `cargo test -p piperine-project --test project` | 53 |
| solver-analyses | `cargo test -p piperine-solver --test analyses` | 26 |
| solver-protocol | `cargo test -p piperine-solver --test protocol` | 81 |
| solver-transient | `cargo test -p piperine-solver --test transient` | 119 |
| transpile-analog | `cargo test -p piperine-transpile --test analog` | 39 |
| transpile-digital | `cargo test -p piperine-transpile --test digital` | 52 |
| transpile-print | `cargo test -p piperine-transpile --test print` | 19 |

## Guard targets at the head of the phase 0 fix (`sc-0-fix`)

Run by the fixer of the phase 0 verification (V-6c); every target of `piperine-repository-guards` and the front-end guard targets, one at a time, `cargo build --workspace --all-targets` clean (0 warnings). At the original baseline commit these were not run (only `lang-refusals` was), which is how the red `proof_ledger` guard (V-1) went unseen: it was red from the commit of the plan.

| Target | Result |
| --- | --- |
| `piperine-repository-guards` lib | 93 passed |
| `authoring`, `boundaries`, `documentation`, `naming`, `ownership`, `proof_ledger`, `structure`, `suite`, `worklists` | 2, 27, 29, 5, 5, 4, 5, 41, 9 passed |
| `piperine-language` `spec_structure` | 38 passed |
| `piperine-language` `refusals` | 10 passed |
| `piperine-language` `msl`, `std`, `pom` | 120, 93, 300 passed |
| `piperine-language`, the whole crate | every target green |

The 382 proofs of spec-closure that name tests its tasks write are listed in `crates/piperine-repository-guards/allowances/proof_ledger.tsv`; each task that writes its test deletes its rows.
