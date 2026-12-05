# Code Clarity: the suite report

The numbers of the test suite before and after the feature (CC-12 AC 1, AC 6). The census columns are
taken by `SuiteCensus::take()` of `piperine-repository-guards` (a static count of the sources: targets
`cargo test` runs, `#[test]` functions in them and in `src/`, targets of three tests or fewer, lines under
`tests/`). There is no build-time column. Test run time is the key metric (user 2026-11-26: "O build não precisa de métrica... Tá de boa"; "Tempo e build é muito relativo... O importante é menor tempo de testes (conjunto mais bem dimensionado deles)"): the goal is a smaller, better-sized suite that runs faster.

## Before

Taken at the base of `feature/code-clarity` plus T1 to T8, after the language server left (T2) and the
guards crate arrived (T3 to T7). Targets declared `test = false` (the buck targets) are not counted.

| Crate | Integration targets | Tests in them | Unit tests (in `src/`) | Targets with 3 tests or fewer | Test lines (`tests/`) | Run s |
|---|---|---|---|---|---|---|
| `piperine` (root) | 26 | 422 | 0 | 3 | 12654 | 271 |
| `piperine-abi` | 11 | 52 | 4 | 5 | 2833 | 0 |
| `piperine-analog-solver` | 13 | 66 | 44 | 4 | 4226 | 0 |
| `piperine-api` | 26 | 228 | 79 | 6 | 6596 | 383 |
| `piperine-cli` | 10 | 195 | 14 | 2 | 4732 | 159 |
| `piperine-digital-solver` | 16 | 164 | 2 | 1 | 5927 | 0 |
| `piperine-interp` | 7 | 57 | 15 | 3 | 2912 | 0 |
| `piperine-ir` | 15 | 162 | 0 | 0 | 10253 | 0 |
| `piperine-lang` | 81 | 1520 | 2 | 4 | 36348 | 288 |
| `piperine-numbers` | 8 | 22 | 0 | 6 | 2739 | 329 |
| `piperine-parity` | 62 | 596 | 49 | 15 | 16591 | 624 |
| `piperine-plan` | 9 | 61 | 6 | 4 | 3125 | 0 |
| `piperine-project` | 5 | 53 | 0 | 0 | 1335 | 0 |
| `piperine-repository-guards` | 8 | 69 | 33 | 3 | 2450 | n/a |
| `piperine-solver` | 56 | 344 | 38 | 22 | 16196 | 3 |
| `piperine-transpile` | 29 | 117 | 53 | 14 | 8999 | 145 |
| **total** | **382** | **4128** | **339** | **92** | **137916** | **2202** |

Against the inventory of `findings.md` 3.1 (taken before T2 and T5): `piperine-solver` is 56 targets, not
58, because `workspace_shape` and `crate_boundaries` moved to the guards crate (T5); `piperine-lang` is
81 targets, not 80, and 1 520 tests, because `suite_hygiene` left it and the nested-reach and
generics-phase-E targets arrived with the base; `piperine-parity` is 62 targets and `piperine-cli`
10 with 195 tests for the same reason. The guards crate holds 8 targets (`boundaries`, `documentation`,
`naming`, `ownership`, `proof_ledger`, `structure`, `suite`, `worklists`) and 33 unit tests.

*Run s*: the before values are those of `findings.md` 3.1, one serial pass over the executables with ngspice, measured at the inventory base `93c831ffc` (2 202 s in all); they were not re-measured at T8, because the full suite runs once, at T155, and that run measures the after value to compare with these.

## After

Taken at T153 on `feature/code-clarity-p24`: the census by `SuiteCensus::take()`; *Run s* is the sum of
the `finished in` times of every test executable of the crate in one `cargo test -p <crate> --no-fail-fast`
pass per crate (ngspice present, buck targets not run), the full-suite run of T155. Four fixture crates
(`-device-`, `-heap-`, `-ir-`, `-language-`, `-numbers-fixtures`) did not exist in the before table; `piperine-repository-guards`
has no before run time ("n/a"). The `piperine-lang` and `piperine-interp` rows of the before table are `piperine-language` and
`piperine-interpreter` here.

| Crate | Integration targets | Tests in them | Unit tests (in `src/`) | Targets with 3 tests or fewer | Test lines (`tests/`) | Run s |
|---|---|---|---|---|---|---|
| `piperine` | 4 | 421 | 0 | 1 | 12518 | 171 |
| `piperine-abi` | 2 | 53 | 4 | 0 | 2545 | 0 |
| `piperine-analog-solver` | 3 | 66 | 45 | 0 | 2202 | 0 |
| `piperine-api` | 6 | 231 | 79 | 1 | 6487 | 318 |
| `piperine-cli` | 3 | 130 | 14 | 0 | 3557 | 236 |
| `piperine-device-fixtures` | 1 | 4 | 0 | 0 | 521 | 0 |
| `piperine-digital-solver` | 3 | 159 | 2 | 0 | 4681 | 0 |
| `piperine-heap-fixtures` | 0 | 0 | 0 | 0 | 0 | 0 |
| `piperine-interpreter` | 1 | 57 | 15 | 0 | 2709 | 0 |
| `piperine-ir` | 2 | 162 | 1 | 0 | 8107 | 0 |
| `piperine-ir-fixtures` | 1 | 2 | 0 | 1 | 60 | 0 |
| `piperine-language` | 17 | 1428 | 2 | 0 | 34764 | 462 |
| `piperine-language-fixtures` | 1 | 7 | 0 | 0 | 64 | 0 |
| `piperine-numbers` | 2 | 22 | 0 | 0 | 2105 | 261 |
| `piperine-numbers-fixtures` | 0 | 0 | 0 | 0 | 0 | 0 |
| `piperine-parity` | 11 | 608 | 49 | 0 | 16210 | 796 |
| `piperine-plan` | 2 | 62 | 6 | 1 | 3162 | 0 |
| `piperine-project` | 1 | 53 | 0 | 0 | 1358 | 0 |
| `piperine-repository-guards` | 8 | 77 | 77 | 1 | 2431 | 96 |
| `piperine-solver` | 7 | 299 | 38 | 1 | 9915 | 5 |
| `piperine-transpile` | 5 | 117 | 62 | 0 | 8639 | 122 |
| **total** | **80** | **3958** | **394** | **6** | **122035** | **2467** |

## Difference

After minus before, for the three columns the feature set out to move: targets, tests, run seconds. A new crate counts against zero.

| Crate | Integration targets | Tests in them | Run s |
|---|---|---|---|
| `piperine` | -22 | -1 | -100 |
| `piperine-abi` | -9 | +1 | +0 |
| `piperine-analog-solver` | -10 | +0 | +0 |
| `piperine-api` | -20 | +3 | -65 |
| `piperine-cli` | -7 | -65 | +77 |
| `piperine-device-fixtures` | +1 | +4 | +0 |
| `piperine-digital-solver` | -13 | -5 | +0 |
| `piperine-heap-fixtures` | +0 | +0 | +0 |
| `piperine-interpreter` | -6 | +0 | +0 |
| `piperine-ir` | -13 | +0 | +0 |
| `piperine-ir-fixtures` | +1 | +2 | +0 |
| `piperine-language` | -64 | -92 | +174 |
| `piperine-language-fixtures` | +1 | +7 | +0 |
| `piperine-numbers` | -6 | +0 | -68 |
| `piperine-numbers-fixtures` | +0 | +0 | +0 |
| `piperine-parity` | -51 | +12 | +172 |
| `piperine-plan` | -7 | +1 | +0 |
| `piperine-project` | -4 | +0 | +0 |
| `piperine-repository-guards` | +8 | +77 | +96 |
| `piperine-solver` | -49 | -45 | +2 |
| `piperine-transpile` | -24 | +0 | -23 |
| **total** | **-302** | **-170** | **+265** |

The suite is 80 targets, not 382, with 3 958 integration tests, not 4 128, the unit tests rising from 339 to 394 (tests that
moved into `src/`), and 6 targets of three tests or fewer, not 92. The run time did not fall in this measurement: the machine was
shared with a second worker building in parallel (`piperine-language` ran 462 s of test time against 288 s before, with no test added there: the
second worker's load is the likely cause, not measured separately), so the seconds column is reported as measured, not claimed as a gain; the per-crate rows
that carry the simulation time (`piperine-parity`, `piperine-api`, `piperine-numbers`) are the long tail both times.
