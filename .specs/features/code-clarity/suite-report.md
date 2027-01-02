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
| **total** | **374** | **4059** | **306** | **89** | **135466** | **2202** |

Against the inventory of `findings.md` 3.1 (taken before T2 and T5): `piperine-solver` is 56 targets, not
58, because `workspace_shape` and `crate_boundaries` moved to the guards crate (T5); `piperine-lang` is
81 targets, not 80, and 1 520 tests, because `suite_hygiene` left it and the nested-reach and
generics-phase-E targets arrived with the base; `piperine-parity` is 62 targets and `piperine-cli`
10 with 195 tests for the same reason. The guards crate holds 8 targets (`boundaries`, `documentation`,
`naming`, `ownership`, `proof_ledger`, `structure`, `suite`, `worklists`) and 33 unit tests.

*Run s*: the before values are those of `findings.md` 3.1, one serial pass over the executables with ngspice, measured at the inventory base `93c831ffc` (2 202 s in all); they were not re-measured at T8, because the full suite runs once, at T155, and that run measures the after value to compare with these.

## After

Taken at T153 on `feature/code-clarity-p24`: the census by `SuiteCensus::take()`; *Run s* is the sum of
the `finished in` times of every test executable of the crate in one serial `cargo test --workspace --no-fail-fast`
pass (ngspice present, buck targets not run), re-measured on an idle machine on 2026-12-05 (V24-1; see below the Difference table). Four fixture crates
(`-device-`, `-heap-`, `-ir-`, `-language-`, `-numbers-fixtures`) did not exist in the before table; `piperine-repository-guards`
has no before run time ("n/a"). The `piperine-lang` row of the before table is `piperine-language`;
the crate `piperine-interp` was removed by the feature `interpreter-removal` (T33), so its after row is zero.

| Crate | Integration targets | Tests in them | Unit tests (in `src/`) | Targets with 3 tests or fewer | Test lines (`tests/`) | Run s |
|---|---|---|---|---|---|---|
| `piperine` | 4 | 593 | 0 | 1 | 21614 | 135 |
| `piperine-abi` | 2 | 117 | 121 | 0 | 5540 | 0 |
| `piperine-abi-conformance` | 1 | 19 | 46 | 0 | 249 | 0 |
| `piperine-conformance` | 1 | 152 | 67 | 0 | 3178 | 0 |
| `piperine-abi-macros` | 1 | 4 | 77 | 0 | 2817 | 0 |
| `piperine-analog-solver` | 3 | 122 | 105 | 0 | 3973 | 0 |
| `piperine-api` | 6 | 1488 | 282 | 0 | 44432 | 172 |
| `piperine-cli` | 3 | 301 | 83 | 0 | 7460 | 87 |
| `piperine-device-fixtures` | 1 | 4 | 0 | 0 | 575 | 0 |
| `piperine-digital-solver` | 3 | 289 | 30 | 0 | 9333 | 0 |
| `piperine-heap-fixtures` | 0 | 0 | 1 | 0 | 0 | 0 |
| `piperine-interp` | 0 | 0 | 0 | 0 | 0 | 0 |
| `piperine-ir` | 2 | 268 | 8 | 0 | 12883 | 0 |
| `piperine-ir-fixtures` | 1 | 2 | 0 | 1 | 60 | 0 |
| `piperine-language` | 17 | 2629 | 29 | 0 | 63034 | 249 |
| `piperine-language-fixtures` | 1 | 7 | 0 | 0 | 64 | 0 |
| `piperine-embedded` | 1 | 11 | 0 | 0 | 1593 | 0 |
| `piperine-mcu` | 1 | 95 | 90 | 0 | 5483 | 0 |
| `piperine-mcu-embassy` | 1 | 1 | 0 | 1 | 113 | 0 |
| `piperine-mcu-fixtures` | 0 | 0 | 7 | 0 | 0 | 0 |
| `piperine-numbers` | 2 | 35 | 0 | 0 | 2466 | 174 |
| `piperine-numbers-fixtures` | 0 | 0 | 0 | 0 | 0 | 0 |
| `piperine-parity` | 12 | 1282 | 91 | 0 | 33865 | 472 |
| `piperine-plan` | 2 | 185 | 8 | 0 | 6761 | 0 |
| `piperine-project` | 1 | 109 | 0 | 0 | 2560 | 0 |
| `piperine-repository-guards` | 9 | 146 | 93 | 1 | 4627 | 27 |
| `piperine-solver` | 7 | 465 | 73 | 1 | 15138 | 1 |
| `piperine-transpile` | 6 | 329 | 106 | 1 | 16740 | 60 |
| `piperine-python` | 0 | 0 | 5 | 0 | 0 | 0 |
| **total** | **88** | **8653** | **1322** | **6** | **264558** | **1377** |

## Difference

After minus before, for the three columns the feature set out to move: targets, tests, run seconds. A new crate counts against zero.

| Crate | Integration targets | Tests in them | Run s |
|---|---|---|---|
| `piperine` | -22 | +171 | -136 |
| `piperine-abi` | -9 | +65 | +0 |
| `piperine-abi-conformance` | +1 | +19 | +0 |
| `piperine-conformance` | +1 | +152 | +0 |
| `piperine-abi-macros` | +1 | +4 | +0 |
| `piperine-analog-solver` | -10 | +56 | +0 |
| `piperine-api` | -20 | +1260 | -211 |
| `piperine-cli` | -7 | +106 | -72 |
| `piperine-device-fixtures` | +1 | +4 | +0 |
| `piperine-digital-solver` | -13 | +125 | +0 |
| `piperine-heap-fixtures` | +0 | +0 | +0 |
| `piperine-interp` | -7 | -57 | +0 |
| `piperine-ir` | -13 | +106 | +0 |
| `piperine-ir-fixtures` | +1 | +2 | +0 |
| `piperine-language` | -64 | +1109 | -39 |
| `piperine-language-fixtures` | +1 | +7 | +0 |
| `piperine-embedded` | +1 | +11 | +0 |
| `piperine-mcu` | +1 | +95 | +0 |
| `piperine-mcu-embassy` | +1 | +1 | +0 |
| `piperine-mcu-fixtures` | +0 | +0 | +0 |
| `piperine-numbers` | -6 | +13 | -155 |
| `piperine-numbers-fixtures` | +0 | +0 | +0 |
| `piperine-parity` | -50 | +686 | -152 |
| `piperine-plan` | -7 | +124 | +0 |
| `piperine-project` | -4 | +56 | +0 |
| `piperine-repository-guards` | +9 | +146 | +27 |
| `piperine-solver` | -49 | +121 | -2 |
| `piperine-transpile` | -23 | +212 | -85 |
| `piperine-python` | +0 | +0 | +0 |
| **total** | **-286** | **+4594** | **-825** |

The suite is 84 targets, not 374, with 6 756 integration tests, not 4 059, the unit tests rising from 306 to 861 (tests that
moved into `src/`), and 5 targets of three tests or fewer, not 89 (every total is the sum of its rows, which the `suite` guard checks). The run time fell: 1 377 s against 2 202 s, 825 s (37 %) less.
The seconds were re-measured after the verifier (V24-1) found the first after value (2 467 s, taken on a machine shared with
a second worker) not comparable. The re-measure was made on 2026-12-05 from 08:56 to 09:19 (-03:00) on an idle machine (load
average 0.5 before it), nothing else running, no cargo build during it: `cargo test --workspace --no-run` first, then one
serial `cargo test --workspace --no-fail-fast`, the `finished in` times of every test executable summed per package
(1 378.7 s unrounded; the table rounds each crate). That is the method of the before value (one serial pass over the executables
with ngspice, buck targets not run). Every test of the pass was green except two guard targets of
`piperine-repository-guards` (`naming`, `suite`), which read the sources while the same task edited them. `piperine-language`
is 249 s against 288 s; the long tail is `piperine-parity`, `piperine-api` and `piperine-numbers`, as before.
