# python-host audit — T1..T22 (`827a0f812..f122c009f`)

Verifier: independent (did not write the code). Worktree `/home/keslarek/Git/piperine-python-audit`, detached at `f122c009f`. Nothing committed or edited in the tree (only `touch` of two `lib.rs` mtimes to force a warning rebuild).

## Verdict: **FAIL**

Most of the binding works: 117/117 pytest pass on an installed wheel, and the API and CLI tests pass with exactly the ledger counts (465). It fails for these reasons:
1. The build gate's `cargo test -p piperine-repository-guards` is **red at the tip** (3 failing tests, all caused by `piperine-python`). `contract.md`'s ledger says "144/144 (not run; no Rust change)" for T15–T22, but each of those tasks changed Rust code.
2. The PYH-07.2 seven-twin value parity is looser than its criterion. It compares against 6-digit CLI text with `abs=1e-12`, which makes diode_rev/diode_iv reverse-current rows vacuous: 1.5e-12 passes for 1.01e-12, and 1.2e-12 passes for 2.01e-12. It also compares no records.
3. The T21 parity gate does not do what its criterion says. Removing a native binding does not fail it (shown below), and it compares no signatures or defaults, so a "changed member" is undetectable.

## Gates run

| Gate | Result |
| --- | --- |
| `cargo build --workspace --all-targets` | PASS, 0 rustc warnings. Cargo 1.100 manifest lints are pre-existing workspace-wide. New for this feature: `unused dependency piperine-api` and `missing [lints]` in `crates/piperine-python/Cargo.toml`. |
| `cargo test -p piperine-repository-guards --no-fail-fast` | **FAIL**: 3 failed. `naming::every_declared_name_is_words_or_glossary` (`session.rs::Reply/reply/SessionWorker/spawn/serve`), `structure::every_crate_states_its_purpose_and_module_map` (`lib.rs` modules `analyses`, `metadata`, `source` missing from the crate module map), `worklists::every_test_only_item_has_a_verdict` (3 stale rows: `Session::drive_pattern`, `set_text`, `source_at`). All other binaries pass (71+20+2+4+5+4+29+2+4). |
| `cargo test -p piperine-api -p piperine-cli --no-fail-fast` | PASS: 465 passed, 0 failed (88+32+61+2+39+26+71+14+18+108+6). Matches the ledger's 319 + 146. |
| `cargo clippy -p piperine-python --features python` | Runs. 24 warnings in `piperine-python`: 21× `result_large_err` from `MappedFailure`, plus `large_enum_variant` (`Command`), `type_complexity`, `collapsible_if`, `unnecessary_map_or`, `needless_question_mark`. Not a repo gate: the whole workspace is not clippy-clean. |
| Python lane | venv `/var/tmp/piperine-audit-venv` (CPython 3.13.5, maturin 1.16, pytest 9.2, numpy, pandas, polars, matplotlib). Ran `maturin build --features python`, then `pip install --no-deps` of the cp311-abi3 wheel, then pytest from `/var/tmp`: **117 passed**. CPython 3.11 is not on the machine, so the abi3 floor is **untested**. |
| Ad-hoc probes | Scripts in `scratchpad/probes/`; results are cited in the findings. |

## Non-negotiables

| Rule | Holds? | Evidence |
| --- | --- | --- |
| No solver/ABI/analysis/transpile change | yes | Diff touches only `piperine-api` (`failure/report.rs`, `settings.rs`, `lib.rs`, `prelude.rs`), the CLI (`run.rs`, `render/diagnostic.rs`, tests), the guards, `Cargo.toml` and `Cargo.lock`. `settings.rs` re-exports `piperine_transpile::Settings` and does not modify it. |
| PyO3 macros only in `piperine-python` | yes, in code | No `#[py*]` attribute outside the crate. The guard permit `FreeFunctionPermit::PythonModule` is crate-agnostic (L4). |
| Ordinary build Python-free | yes | Crate is outside `default-members`. `pyo3` is optional behind the `python` feature, and every binding module is `#[cfg(feature="python")]`. |
| host-iii not exposed or stubbed | yes | `test_force_release_waits_read_and_run_until_are_absent` and `test_no_user_callback_or_cancellation_is_exposed` pass; there is no such member in the `.pyi`. |
| Rust/Python parity (MD-88) | partial | `Session::statistics`/`TransientStatistics` are excepted although the design maps them (M3). Some facade-only behaviour diverges (L6, L7). The gate is weak (H3, M1). |

## Per-task tables

### T1 Contract
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Public host items listed with signatures | `contract.md` lists items with `file:line` | yes |
| Seven twins recorded | `contract.md` | yes |
| Baseline counts | 310/144/143-of-144 recorded; the guards baseline was known-red | yes |
| No source change | commit 3f3b959fc is docs-only | yes |

### T2 Package scaffold
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Member outside default-members | `Cargo.toml:26` | yes |
| `python` feature enables PyO3 | `crates/piperine-python/Cargo.toml` | yes |
| pyproject names module, source dir, feature | `pyproject.toml` `[tool.maturin]` | yes |
| Build passes without Python | build gate passes | yes. New manifest warning `unused dependency piperine-api` (L1) |
| No host behaviour yet | — | yes |

### T3 Importable extension
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Import from outside checkout | pytest run from `/var/tmp` against the installed wheel | yes |
| `__version__`, `_piperine` tested | `test_import.py` | yes |
| Gate commands recorded | `contract.md` §Gate commands | yes. `tasks.md` still documents `maturin develop`, which is editable; `test_the_gate_inspects_the_installed_module_not_only_the_stub` would fail under it (inconsistency, L-level) |

### T4 Failure report
| Criterion | Evidence | Holds |
| --- | --- | --- |
| One host-level entry point | `Failure::report` (`failure/report.rs`); CLI `DiagnosticReport::write` delegates to it | yes |
| `piperine check` byte-identical | Moved code is identical to the CLI code; `check_writes_the_host_report_byte_for_byte` compares CLI stderr to `Failure::report`; `check_renders_every_diagnostic_and_exits_1` still passes | yes |
| Tests: language / package / request | 4 unit tests | yes. They use `contains`/`ends_with`, which are looser than equality, but the CLI byte test closes that gap |
| api + cli pass | 465 pass | yes |

### T5 Runtime settings selection
| Criterion | Evidence | Holds |
| --- | --- | --- |
| One helper, same precedence | `RuntimeSelection::{resolve,backend_resolve}`. Semantics are equal to the old CLI `backend()` because `Backend::choose` only parses the winner | yes |
| CLI uses it; output unchanged | `run.rs::selected/backend`; existing CLI tests pass | yes |
| Tests: flag/variable/key/default, named compiler | 8-pattern table test; `a_named_compiler_that_cannot_run_is_a_backend_error` | yes |

### T6 Typed failures
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Every variant has a class and a test | Rust `MappedFailure::of` is an exhaustive match with Rust unit tests for all 8 variants. The **Python** tests construct exceptions from hand-written dicts through `_FailureMap.map`, so they mirror the factory and would pass with a broken mapping (M4) | yes (Rust); weak (Python) |
| Codes, stages and order survive | Rust tests plus `test_several_check_failures_are_one_exception_group` (real) | yes |
| `str(error)` == check report | Python test feeds the fixture text into the factory (mirror). A probe on a real `Project.check()` confirms `str(e) == type_error.report` | holds in fact; the test does not prove it |
| Test-only path | `_FailureMap.map/map_all/backend` ship in the installed module and are blanket-exempted from the parity gate (M4) | no (rule "a test-only code path is not acceptable") |

### T7 Project
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Package and lone file by Rust rules | `test_project.py`; `NativeProject::opened` uses `is_dir` to choose `at` or `file` | yes |
| Runs in manifest order / empty | tests | yes |
| check → exception / ExceptionGroup | real two-fault fixture | yes |

### T8 Session selection
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Named/sole/zero/multiple as Rust | `test_session.py` (zero-runs case only through the lone-file analysis rule) | yes |
| Unknown key / bad value → P0010 before run | tests | yes. Note: `csv=`, `records=`, `plot=`, `all_checks=` keywords are accepted and silently do nothing (L5) |
| `Session(path)` alias, `time_resolution` | tests | yes |

### T9 Run and typed results
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Same typed table | per-type value/dtype asserts | yes |
| Second run refused | `test_a_second_run_is_the_rust_refusal` | yes |
| Records order, failed-run prefix | `fails_after_emit` fixture | yes |
| Manifest destinations create no files | test | yes |
| Value contract rows and dtypes | `test_table.py`, `test_run.py`: 2**53+1, Int<100>, f16/f32/f128 bits, None/Some(None)/ABSENT/NaN | yes. No explicit *mixed* column case |
| Empty/missing/ambiguous; outlive close | tests | yes |

### T11 CSV
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Round trip, composites, absence, no rerun, IoError | `test_csv.py` | yes |

### T12 DataFrames
| Criterion | Evidence | Holds |
| --- | --- | --- |
| pandas/Polars present and absent | patched import | yes. pyproject declares no extras (M2) |
| Duplicate refusal, no mutation | tests | yes |

### T13 Plot
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Labels and values | `test_plot.py` (RC step) | yes |
| Missing extra vs unplottable | tests | yes, but the `piperine[plot]` extra the error names does not exist (M2) |

### T14 Verdict
| Criterion | Evidence | Holds |
| --- | --- | --- |
| pass/fail/fatal/targets | CLI fixtures | yes |
| Refuses before run; negative target | tests | yes |

### T15 Metadata and params
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Structural bind before elaboration | `param_texts={"m.md":"Open"}` changes the result | yes |
| Exact wide input and E0802 | tests (rejection only through `param_texts`) | yes |
| Order, `where`, structural | tests | yes |

### T16 Node sources
| Criterion | Evidence | Holds |
| --- | --- | --- |
| DC/AC/PWL, E0810, refusals change nothing | `test_source.py` | yes. Expected values are analytic, not a Rust-host run |

### T17 Every analysis
| Criterion | Evidence | Holds |
| --- | --- | --- |
| 9 analyses each asserted; DC axis first; noise report | `test_analyses.py` | yes |
| `sens_divider` matches the Rust host | hard-coded numbers, not a Rust-host comparison | partial (L) |

### T18 Host actions
| Criterion | Evidence | Holds |
| --- | --- | --- |
| drive/set_at mixed run | hard-coded expectations | yes |
| Refusal codes; refused action changes nothing | `test_every_drive_and_set_refusal...`. The final "records == []" check is weak: no edge would occur anyway for most refused cases | mostly |
| host-iii absent | test | yes |
| Where | the task says `src/host.rs`; the actions live in `session.rs` | cosmetic |

### T19 Responsive native calls
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Another thread runs | `allow_threads` around the channel wait; the switchinterval=1s test discriminates | yes |
| Busy and closed refusals | `try_lock` on a `Mutex` held across the wait; tests | yes. A poisoned mutex would report "in flight" forever (L) |
| No callback; cancellation documented | module doc and test | yes |
| Guards | introduced the `naming` guard failure (H1) | **no** |

### T20 Backend errors
| Criterion | Evidence | Holds |
| --- | --- | --- |
| rust/interp and env precedence | tests | yes |
| Invalid compiler → BackendError with cause | test plus the CLI twin test | yes |
| No fallback; interp runs | test | yes |

### T21 Host surface parity gate
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Covers bound ops; exact exceptions, no wildcard | 273 rows, no `*` | yes |
| Removing a native binding fails | Test drops **table rows**, not a binding. Probe: removing `run` from the installed `_Session` inventory gives `problems() == []` (H3) | **no** |
| Unbound Rust member fails | injected key | yes (names only) |
| "changed" member / signatures / defaults | none compared; "changed" test only adds a bogus Python name (M1) | **no** |
| Inspects installed module | yes | yes |
| Inventory completeness | only `pub use`-re-exported types plus `pub fn/const` in `impl` blocks; no struct fields, enum variants or free fns; `_FailureMap` blanket-exempt | partial |

### T22 API test matrix
| Criterion | Evidence | Holds |
| --- | --- | --- |
| Every bound op has a row naming a real test | name-only AST lookup; does not check the test calls the member. `Failure.report`/`Failure.stage` point at mirror tests (M4) | partial |
| Missing/removed/stale row fails | tests | yes |
| Installed package; seven twins | twins registered, but loosened (H2) | partial |

## Findings

The `Closed` column names the commit that closes each finding (filled as each lands).

| ID | Sev | file:line | What is wrong | Concrete failure scenario | Suggested fix | Closed |
| --- | --- | --- | --- | --- | --- | --- |
| H1 | High | `crates/piperine-python/src/session.rs` (Reply, SessionWorker, spawn, serve); `src/lib.rs:1-15`; `crates/piperine-repository-guards/worklists/test_only_items.tsv` | Repository guards are red at the tip: naming, crate module map, and 3 stale worklist rows | `cargo test -p piperine-repository-guards` fails 3 tests, so the build gate fails and the branch cannot hand off | Rename to glossary words or add glossary entries; list `analyses`, `metadata`, `source` in the `lib.rs` module map; delete the 3 stale rows | b195a7b8a |
| H2 | High | `.specs/features/python-host/contract.md:325-349` | Ledger records guards "144/144 (not run; no Rust change)" for T15–T22, but each added or changed `crates/piperine-python/src/*.rs` | Evidence misreports a red gate as green | Run the guards per task; correct the ledger | b195a7b8a |
| H3 | High | `crates/piperine-python/tests/test_seven_twins.py:58` | Parity oracle is 6-digit CLI text with `rel=2e-5, abs=1e-12`. diode_rev/diode_iv currents are about 1e-12..2e-11, so `abs` dominates. Records are not compared. The comparison is not against Rust-host typed values | Python returning 1.5e-12 for 1.010081e-12, or 1.2e-12 for 2.010170e-12, passes (probed). PYH-07.2 "same values" is unproven | Compare against the Rust host's typed `Table`/records (for example a small Rust test binary or `piperine run --csv` with full precision), using exact or tight relative tolerance and `abs` far below the signal | 2bc3aa13d |
| H4 | High | `crates/piperine-python/tests/test_host_surface.py:227-238,276-283` | The gate only checks native→row; a bound row resolves through the Python facade, so a removed native method is invisible. The "missing binding" test drops table rows instead | Delete `fn run` from `#[pymethods] NativeSession`: the parity gate still passes (probe: `problems()==[]`); only behaviour tests catch it | For each bound row, require the corresponding `_Native` member (map facade→native) and fail when it is absent; test by removing an entry from the installed inventory | fc6cc8c6e |
| M1 | Medium | `test_host_surface.py` (whole gate) | Names only: no signature, parameter or default comparison despite PYH-07.1/design ("signatures, defaults") | A Rust `Session::drive(port, value, at, mode)` gains an argument; the gate stays green | Inventory Rust fn signatures (syn or rustdoc JSON) and compare against `inspect.signature` and `.pyi`; add struct fields and enum variants | 5bc796ce7 (names, arity), this commit (Option defaults, public fields, enum variants; reviewed adaptations in `SHAPE_ADAPTATIONS`) |
| M2 | Medium | `crates/piperine-python/pyproject.toml` (no `[project.optional-dependencies]`); `python/piperine/table.py:160` | `piperine[plot]` (and pandas/polars extras) are not declared, but the spec and error message direct users to `piperine[plot]`. Tests import pandas/polars/matplotlib at module top, so the tasks.md gate (`pip install maturin pytest`) errors at collection | `pip install piperine[plot]` warns "no extra plot" and installs no matplotlib | Add `plot = ["matplotlib"]`, `pandas = [...]`, `polars = [...]` extras; install them in the gate | 11a8974ef |
| M3 | Medium | `crates/piperine-python/tests/host_surface.tsv` (`Session::statistics`, `TransientStatistics*` rows) | Excepted as "not exposed", but `design.md:73` maps `statistics` → `.statistics` | A current Rust capability is missing from Python, contrary to the approved design and MD-88 | Bind `Session.statistics` or get a reviewed design change | fc6cc8c6e |
| M4 | Medium | `crates/piperine-python/src/failure.rs:166-268`; `tests/test_errors.py` | `_FailureMap.map/map_all/backend` is a test-only constructor shipped in the installed module and blanket-exempted from the gate. The Python failure tests are mirrors of it; matrix rows for `Failure.report`/`Failure.stage` point at those mirrors | Breaking `MappedFailure::of` class/stage mapping would not fail any Python test (only the Rust unit test) | Remove the factory; test failures through real operations (check, request, backend env), e.g. assert `str(e) == fixture` on real `type_error` check | fc6cc8c6e |
| L1 | Low | `crates/piperine-python/Cargo.toml:12` | `unused dependency piperine-api` and missing `[lints] workspace = true` manifest warnings in the default build | Zero-warnings rule on newer cargo | Add `[lints] workspace = true`; make `piperine-api` usage unconditional or accept | 626ec7430, d41a72da4 |
| L2 | Low | `src/value.rs:67,73`; `src/record.rs` `analysis_name` | Matches enums by `format!("{x:?}")` strings | A renamed or new variant becomes a runtime `RuntimeError` instead of a compile error (breaks exhaustive-match intent) | Re-export the enums from `piperine-api` (or add `name()` accessors) and match exhaustively | fc6cc8c6e |
| L3 | Low | `tests/conftest.py:16` | Hardcoded shared compile cache `/var/tmp/piperine-python-host-cache` is used by every worktree (implementer and audit) | Cross-worktree cache interference, against build-hygiene rule | Use a per-run `tmp_path_factory` or a worktree-derived path | 2bc3aa13d |
| L4 | Low | `crates/piperine-repository-guards/src/scan_visitor.rs:130` | `#[pymodule]` free-fn permit applies in any crate | A `#[pymodule]` elsewhere passes the guard, though MD-87 limits it to `piperine-python` | Gate the permit on the crate path | fc6cc8c6e |
| L5 | Low | `src/request.rs:24-28` | `csv`, `records`, `plot`, `all_checks` keywords accepted and ignored | `session(csv="x.csv")` silently writes nothing (probed) | Refuse CLI-only destination keywords with P0010 | fc6cc8c6e |
| L6 | Low | `python/piperine/backend.py:24` | `Backend("x")` raises `ValueError`, not `RequestError(P0010)`; `ALL` is a duplicated literal | Divergent validation from Rust | Route through `_Backend.parse`; derive `ALL` from Rust | fc6cc8c6e |
| L7 | Low | `src/session.rs:358` `drive_value` | Only `PyBool`/`PyInt`/`PyFloat`; `np.int64`/`np.bool_` raise `TypeError` | `drive("level", table[...][0], 0)` fails (probed) | Accept `__index__` / numpy bool | fc6cc8c6e |
| L8 | Low | `src/table.rs` `column(index: usize)` | Negative index raises `OverflowError` | `table.column(-1)` (probed) | Accept `isize`, or map to `IndexError` | fc6cc8c6e |
| L9 | Low | `.specs/STATE.md` | MD-89 is cited by spec and design but not recorded | Decision log incomplete | Add MD-89 | 11a8974ef |
| L10 | Low | `crates/piperine-repository-guards/worklists/long_functions.tsv` | New `KeywordOverrides::read` added with verdict `-` (worklisted instead of split) | Long function enters debt | Split into a table-driven key dispatcher | fc6cc8c6e |
| L11 | Low | Python lane | CPython 3.11 floor not validated (only 3.13 here); `ExceptionGroup` and abi3-py311 look 3.11-safe by reading | Floor regression undetected | Add a 3.11 lane | validated, no code change: CPython 3.11.18 (uv, venv /var/tmp/piperine-py311-venv), cp311-abi3 wheel, 116 passed + 8 twins |
