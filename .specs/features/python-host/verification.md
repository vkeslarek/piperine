# Python Host verification

**Round**: final (after the merge of main, HEAD 7eadc1cf0)
**Verdict**: PASS - every finding (F1-F15, R1, R2) is closed; the proofs are 169/0 at 3e4ffa506 (the merged code; 7eadc1cf0 changes only `proofs.md`); every check's test exercises its criterion
**Proofs**: round 1 at 31a763506; round 2 at 12613a62c (168 pass); final at 3e4ffa506 (169 pass, 0 fail), HEAD 7eadc1cf0
**Verifier**: independent sub-agent (author != verifier), round 1 and round 2 on 2026-12-05

Round 1: the binding behaved as the spec says in every probe except the two `py init` edge cases
(F2, F3); the verdict failed on a red guard (F1), those edge cases and checks looser than their
criteria. The final verification and round 2 follow; the round-1 detail and every finding are further down.

## Final verification (HEAD 7eadc1cf0)

Main was merged in at 35367bd94; that merge brought in b612dab69 (code-clarity). The worklist fixes are 7f7942686
and 87749463e. Read since round 2: the closures of R1 and R2, the code diff from 6ce2fea32 to HEAD under
`crates/piperine-python`, `piperine-api/src` and `piperine-cli/src`, and `proofs.md`.

| Item | Judgement |
| --- | --- |
| R1 (afa0301fb) | closed - `test_book.py` no longer imports Matplotlib. The plot claim host~e526b25f moved to `test_plot.py::test_a_plot_is_the_axes_of_every_numeric_column_against_the_first`. That module skips without the extra, and the test asserts one line per numeric column after the first. It is cited by C33 and green in `proofs.md` |
| R2 (9adf149dc) | closed - the evidence is now stated correctly in `contract.md`: the regulated rows are inside SPEC §2 and the soft-start rows have no reference. The user approved the Book on 2026-12-05 ("Eu revisei o book, gostei batante", `tasks.md` Handoff). The repin was part of that review; the approval is general and does not mention the repin by name |
| The merge of main | It renames and moves the `piperine-api` sources (`host.rs` and `source.rs` move under `session/`). The parity gate reads `rglob("*.rs")`, and `test_request_keys.py` reads `request/overrides.rs`, which still exists. Both are green in the Python lane at 3e4ffa506. The `piperine-python` sources change only in doc text and `lib.rs` lines (2 lines each) |
| `proofs.md` | All 35 checks have rows, every row passes, every `Run` group and the five `**Build**` commands exit 0, and C33's new R1 proof is present. 7eadc1cf0 differs from 3e4ffa506 only in `proofs.md` |
| `cargo test -p piperine-repository-guards` at 7eadc1cf0 | exit 0: every target passes, including `worklists`, over the final `proofs.md` (run through `/var/tmp/piperine-lowmem.sh 2500M`) |
| Every check exercises its criterion | yes - the `## Checks` table below, with the round-2 updates to C2, C4, C5, C7, C10, C17, C18, C21, C28, C30, C34 and C35, and C33's new test |
| long-run C47 `grid::a_skipped_reference_still_runs_the_twin` (70/1) | agreed: not python-host's. Python-host changes nothing in `piperine-parity` except a comment in `source_carriers/nets.rs`. The failure is how the line is printed, not the test's verdict. A likely cause: `piperine-lowmem.sh` sets `RUST_TEST_THREADS=1`, and on one thread libtest prints `test … ` before the body runs, so the test's own SKIP line always lands inside `... ok` under `--nocapture`. It is for main to fix |

Gate note: `validate_verification.py` compares the `**HEAD**` of `proofs.md` with HEAD. It refuses 7eadc1cf0, and it will
refuse this verification commit too, until `check_proofs.py` runs once more at the final HEAD. Those commits change
only `.specs/`.

## Round 2 (HEAD b3abcd893)

Each closing commit was read, and each changed test was judged on whether it would fail if its
claim were false. Runs and probes at HEAD:

| Run or probe | Result |
| --- | --- |
| `cargo test -p piperine-cli --test book_buck` | ok (1 passed, 47 s): the binary prints the repinned listing |
| `params={"Step.r1.r": True}` / `False` / `2000` | `E0802` "refuses the value `true`: it is not a number" / `false` likewise / accepted as 2000.0: the CLI's `--param Step.r1.r=true` gives the same text |
| `params={"Top.r1.flag": True}` on a `bool` device param; `--param Top.r1.flag=true` | both `E0802` "the value does not fit the first field of the layout": Python and the CLI agree. That a `bool` device param cannot be written before elaboration at all is a Rust-host behaviour outside this feature |
| `validate_verification.py python-host` | 1 error: `proofs.md` was written at 12613a62c, HEAD is b3abcd893 |

| Finding | Closing commit | Closed? | Would the test now fail if the claim were false? |
| --- | --- | --- | --- |
| F1 | 574fa7723 | yes | yes - the 12 stale rows are gone and `**Run guards**` is now the whole package (`cargo test -p piperine-repository-guards`), green in `proofs.md` |
| F2 | 4adb6f1a7 | yes | yes - `py.rs:225` asserts the whole line, "…has no such run; the available runs are: op, step" |
| F3 | 4adb6f1a7 | yes | yes - asserts the whole line "there is no `Piperine.toml` in this directory"; checked before anything is created |
| F4 | 641e1ff1a | yes | yes - an aliased run equals a `resolution` run column for column and differs from the default |
| F5 | 3052641bf | yes | yes - code, file, line, column and excerpt of one and of two diagnostics, in order, and `code is None` for two |
| F6 | 9467b230f | yes | yes - `test_every_rust_request_key_is_a_python_keyword_or_a_reviewed_exception` compares the fields of `RequestOverrides` with the keys the host lists, so a new field fails; each untested key now reaches the design (a `simparam` read of the tolerance itself, a bistable `nodeset`, `streams`, round counts) |
| F7 | e18dc38b2 | yes | yes, with a heuristic - the AST markers a test reaches must include the member; `test_a_row_whose_test_does_not_call_the_member_fails_the_matrix` holds it. Name-based and loose for `__init__` rows (any `Session` or `open` passes), which is acceptable for a review sheet |
| F8 | b03d54250 | yes | yes - parameters compared in order (reviewed tuples give the whole Python list) and an `Option` parameter must default to `None`; both mutations are tested |
| F9 | 762510a18 | yes | yes - one valid rise after the refusals gives exactly `edge`, `tick` with `level` 7 and `t` 1 µs; a refusal that scheduled a drive would change them |
| F10 | e9e91bb6c | yes | yes - a `bool` is read as the text `true`/`false`; the test asserts the exact CLI report |
| F11 | d6d07dd8a | yes | yes - `test_the_buck_readme_sketch_is_marked_as_deferred_to_host_iii` (see R1 for the module it sits in) |
| F12 | ec60dcacb | yes | yes - ten `host~` rows are now `holds`, each held in `test_book.py`, `test_project.py` or `test_verdict.py` at the code the sentence describes, and `the_python_outcome_claims_are_held_by_the_installed_package_test` holds that those tests name them. The six rows left as `prose` are framing sentences, the `Settings`/`RuntimeSelection` API description and the value-table cell "An integer up to 64 bits" |
| F13 | d2043f585 | yes | yes - `pyo3` and `piperine-api` optional, default features empty, only `python` enables `dep:pyo3`, and no other manifest names `pyo3` or the extension |
| F14 | 641e1ff1a | yes | yes - the `step` run's table starts with `time` and has 6 rows, and `op`'s columns differ |
| F15 | 0a291ad80, 3140287da | yes | recorded by the orchestrator from the user's words; not a test |

### The Book repin (b3abcd893)

Only the `piperine run startup` listing of chapter 15 (`cli#56`) changes: 1 194 rows, only the
`Startup.buck.vout` column. The largest move is 0.75 % relative (6.966992e-1 to 7.018927e-1 at
234 µs, 5.2 mV during soft-start). The last row moves from 0.8025999 to 0.8024729 V. This branch
changes no solver code (round 1 checked the diff), and `book_buck` passes at HEAD with the new
numbers, so `main` prints the same numbers and its listing was already red there, as the commit
says.

Judged against CLAUDE.md ("Book/golden numbers may move after a solver change only while they
stay within ngspice/analytic tolerance"):

- **Where a reference exists, the move stays inside it.** In regulation the rows stay within
  SPEC §2's 0.8 V ± 10 mV, which `buck_closed_loop::the_output_settles_within_10_millivolts_of_0_8_volts`
  holds. The prose next to the listing says "within 3 mV of 0.8"; the new last row is 2.47 mV
  away.
- **The soft-start rows, where the 0.75 % move happens, have no ngspice or analytic reference.**
  The commit says "the buck parity targets against ngspice stay green, so the move is inside the
  parity tolerance". No buck target compares this run with ngspice: `buck_closed_loop` checks
  modes, codes, the regulation mean and the shoot-through checks. The power-stage targets use
  `ToleranceContract::TRAN_VOLTAGE` (reltol 1e-3), and this move is seven times that. So the rule
  holds as far as it can be applied, but the commit's evidence does not support its claim (R2).
  The repin is acceptable. Whether a soft-start waveform with no reference may be repinned at all
  is the user's call.


## What was run beyond the proofs

| Run | Result |
| --- | --- |
| `pytest tests/test_setup.py` (installed package, real `py init`) | 3 passed (450 s). The venv it creates holds a non-editable install from `file://…/crates/piperine-python`, `numpy` and `pytest` only: no Matplotlib, pandas or Polars, and `import piperine` works there. |
| Fresh CPython 3.11.18 venv (`uv`), the cp311-abi3 wheel, no extras | `import piperine` works outside the checkout; `test_import`, `test_table`, `test_errors`, `test_project`, `test_dataframes` 20 passed, 1 skipped (DataFrames absent). |
| `cargo test -p piperine-api --test host twins` | ok: the Rust host's typed tables are the seven `.typed` oracles exactly. |
| `cargo test -p piperine-repository-guards` (all targets, not only `boundaries`) | **FAILED**: `worklists::every_unnamed_test_has_exactly_one_verdict` (F1). Every other target passes. |

Own examples (throwaway scripts, not committed), all against the installed wheel:

| Probe | Result |
| --- | --- |
| `time_resolution=1e-7` vs `resolution=1e-7` vs default on `rc/step` | identical to `resolution`, different from the default: the alias works (the test does not show it, F4). |
| `Int<100> = 5` column (a wide integer kind whose value fits `int64`) | `object` of exact `int`, as the value contract says. |
| An `Option<f64>` signal that turns `Some` at 1 µs | `opt` object `[None, Some(2.5), Some(2.5)]`, `opt.value` object `[ABSENT, 2.5, 2.5]`; a bool signal is `bool`. |
| A writable copy of a column (`flags.writeable = True`, then write) | the table's next snapshot is unchanged. |
| Two type errors in one file, `Project.check()` | one `DiagnosticsError`, `code None`, `diagnostics` `[(E0180, 1, 25), (E0180, 1, 41)]` in order; `str(error)` is byte for byte what `piperine check` prints. |
| A parse error (`E0900`), `str(error)` vs `piperine check` | byte for byte identical. |
| `diagnostics` of the `type_error` fixture | `Diagnostic('E0180', …, file='lib.msl', line=2, column=18, excerpt='    flag: bool = 1.5;')`. |
| `reltol`, `abstol`, `vntol`, `trtol`, `streams`, `simparam` keywords | each changes the result as it should; bad values of `reltol`, `nodeset`, `maxmicro`, `per_decade` are `RequestError` P0010. |
| Refused drives (`1`, `1.0`, `300`, `True`, past `stop`, an `out` port) then one valid rise | exactly one `edge` and one `tick` record with the valid values: the refusals changed nothing. |
| `metadata()` after a run; `backend="interp"` transient | works; `Built('interpreted', None)`. |
| `params={"Step.r1.r": True}` | accepted as `1.0` (F10); the CLI's `--param Step.r1.r=true` is `E0802`. |
| `piperine py init --run nope` | `error: run \`nope\`: the project . has no such run`: no available run names (F2). |
| `piperine py init` in a directory with no `Piperine.toml` | `error: project .: the package failed with 1 error(s): E0170`: `Piperine.toml` is not named (F3); no venv and no test written (holds). |
| `py init` with `PIPERINE_PYTHON_SOURCE`, with the checkout found upward, outside the checkout with neither | installs that source; installs the found checkout; fails naming `--source` and `PIPERINE_PYTHON_SOURCE`. |
| `py init` in a project with no runs | writes a test that only opens the project (no invented run). |

## Checks

| Check | Test | Holds |
| --- | --- | --- |
| C1 | `test_import.py` `test_the_wheel_carries_the_stable_abi_tag_of_the_floor`, `test_the_package_is_imported_from_the_installation_not_the_checkout`; `test_setup.py` `test_init_creates_the_environment_and_the_test` | yes - the WHEEL tag `cp311-abi3-` is read from the installed distribution; the setup venv installs from source, non-editable, with no plot or DataFrame package |
| C2 | `boundaries` `default_members_are_the_green_crates` | partly - adding `piperine-python` to `default-members` fails the drift guard; nothing holds that `pyo3` stays an optional dependency, which is what keeps `cargo build --workspace` Python-free (F13) |
| C3 | `test_project.py` `test_a_package_opens_and_lists_its_runs_in_manifest_order`, `test_a_lone_file_opens_with_no_run_table`, `test_a_file_under_the_package_src_is_refused` | yes |
| C4 | `test_session.py` `test_a_named_run_is_selected` and five more | partly - `op` and `step` of `examples/rc` share the top `Step`, so asserting `top == "Step"` and `backend` cannot tell which run was selected; the same holds for the `Session(path)` alias test (F14) |
| C5 | `test_session.py` `test_time_resolution_is_the_resolution_alias` and eight more | partly - unknown keys, bad values, CLI-only keys and backend precedence are held; the alias test asserts only that `time_resolution` is accepted, not that its value is the resolution (F4) |
| C6 | `test_run.py` `test_manifest_output_destinations_create_no_files`, `test_a_second_run_is_the_rust_refusal`; `test_errors.py` `test_the_library_prints_nothing` | yes |
| C7 | `test_host_surface.py` `test_the_checked_in_table_covers_the_installed_host_surface`, `test_a_changed_signature_fails_the_gate`, `test_a_changed_default_or_shape_fails_the_gate` | partly - the signature check accepts any permutation of the parameter names and the default check compares which parameters have defaults, not their values (F8); `RequestOverrides` is excepted whole, so its fields are never compared (F6) |
| C8 | `test_host_surface.py` `test_every_signature_adaptation_names_a_bound_row` | yes |
| C9 | `test_host_surface.py` `test_a_missing_binding_and_an_unbound_rust_member_each_fail`, `test_a_removed_native_binding_fails_the_gate` | yes - removing `_Session.run` from the installed inventory fails although the facade still resolves |
| C10 | `test_host_surface.py` `test_a_stale_row_a_wildcard_and_a_changed_member_each_fail` | partly - a stale, wildcard or unresolvable row fails; a new Rust request key (a field of the excepted `RequestOverrides`) changes nothing in the gate (F6) |
| C11 | `test_host_surface.py` `test_a_stale_row_a_wildcard_and_a_changed_member_each_fail` | yes |
| C12 | `test_table.py` (six tests), `test_python_edges.py` `test_a_negative_column_index_counts_from_the_last_column` | yes - values and dtypes asserted exactly, bits for f16/f32/f128; probes for a small wide integer and a partly absent column agree |
| C13 | `test_csv.py` `test_csv_expands_composites_keeps_types_and_never_reruns`, `test_a_write_failure_is_io_error_naming_the_path` | yes |
| C14 | `test_dataframes.py` (five tests) | yes |
| C15 | `test_run.py` (five record tests) | yes |
| C16 | `test_verdict.py` (seven tests) | yes - the last margin per target is held on a fixture that sets each target twice |
| C17 | `test_errors.py` `test_every_failure_variant_has_its_exception`; `test_project.py` `test_one_check_failure_raises_its_mapped_exception`, `test_several_check_failures_are_one_exception_group` | partly - each variant is held through a real failing operation; "multiple diagnostics retain their order and individual codes" has no Python test: `Failure.diagnostics` is asserted nowhere (F5) |
| C18 | `test_errors.py` `test_the_cli_report_is_the_exception_text`; `a_language_diagnostic_has_its_code_file_line_excerpt_and_stage`; `check_writes_the_host_report_byte_for_byte` | partly - `str(error)` is held byte for byte; the structured source diagnostics PYH-06.2 requires the exception to carry are held only on the Rust side, never in Python (F5) |
| C19 | `test_host_surface.py` `test_the_checked_in_table_covers_the_installed_host_surface`, `test_the_gate_inspects_the_installed_module_not_only_the_stub` | yes - an independent enumeration of `pub fn` in `piperine-api/src` finds only methods of non-re-exported types outside the inventory |
| C20 | `test_seven_twins.py` `test_a_twin_matches_the_rust_host_values[*]`, `test_the_oracle_resolves_the_reverse_currents_a_loose_tolerance_would_hide` | yes for tables - exact equality to the `.typed` oracle, which `crates/piperine-api/tests/host/twins.rs` holds to the Rust host (ran green); the record half is vacuous, every twin delivers 0 records |
| C21 | `test_api_matrix.py` `test_every_bound_operation_has_a_matrix_row_and_a_real_test` | partly - the matrix requires that a test of that name exists, not that it calls the member (F7); read by hand, every row's test does exercise its member |
| C22 | `test_api_matrix.py` `test_removing_a_row_or_a_test_fails_the_matrix`, `test_a_stale_row_and_an_uncovered_bound_operation_fail` | yes |
| C23 | `test_api_matrix.py` `test_the_matrix_uses_the_surface_keys_and_registers_the_seven_twins`, `test_the_matrix_runs_from_the_installed_package` | yes |
| C24 | `test_metadata.py` `test_a_structural_param_text_selects_its_shape_before_elaboration`, `test_an_exact_integer_and_a_wide_integer_keep_their_digits`, `test_an_out_of_range_param_text_is_the_rust_e0802` | yes |
| C25 | `test_metadata.py` (three), `test_source.py` (four) | yes |
| C26 | `test_analyses.py` (nine) | yes - each analysis's columns, order and values against analytic or reference numbers; the dc axis is first |
| C27 | `py_init_creates_the_venv_and_the_test`; `test_setup.py` `test_init_creates_the_environment_and_the_test`, `test_init_leaves_the_manifest_unchanged` | yes |
| C28 | `py_init_names_the_failing_step`, `py_init_flags_parse`, `an_invalid_py_flag_is_a_usage_error` | no - the test asserts only the error prefixes; the spec's edge cases fix more and the CLI does not meet them: an unknown `--run` lists no run names (F2), a missing project does not name `Piperine.toml` (F3); `PIPERINE_PYTHON_SOURCE` and the upward search have no test (probed: they work) |
| C29 | `py_init_run_writes_a_test_that_runs_it`, `py_init_a_second_run_keeps_the_venv_and_the_test_until_forced`, `py_alone_prints_its_help`; `test_setup.py` `test_the_generated_test_passes_in_that_environment` | yes |
| C30 | `test_host_actions.py` (eight), `test_source.py` (two) | partly - codes and event order are held; in `test_every_drive_and_set_refusal_is_the_rust_code` the closing "the refused actions changed nothing" is vacuous: with no valid stimulus there are no records whatever the refusals did (F9); the pattern, text and source tests do hold it |
| C31 | `test_runtime.py` (four) | yes - with a 1 s switch interval the worker can advance only if the native run releases the GIL |
| C32 | `test_backend.py` (four), `a_named_compiler_that_cannot_run_is_a_backend_error` | yes |
| C33 | `test_plot.py` (three), `test_extras.py` `test_the_extras_the_error_messages_name_are_declared` | yes |
| C34 | `test_book.py` `test_every_python_listing_of_the_book_has_its_output`, `test_the_listing_prints_what_the_book_shows[*]`; `the_python_listings_are_the_ones_the_installed_package_tests_run` | partly - every Book Python listing runs and prints what the Book shows; "the README holds no Python example" holds only for the root README: `examples/buck/README.md` keeps a Python sketch whose marker is stale and does not name `host-iii` (F11) |
| C35 | `every_cli_listing_of_the_book_is_what_the_binary_prints`, `the_rust_listings_build_and_print_what_the_book_shows`, `every_host_listing_selects_lines_inside_its_block`, `the_library_refuses_and_fails_as_the_chapter_says`, `the_python_only_claims_are_held_by_the_installed_package_test` | yes for the listings PYH-15.2 names; chapter 23's outcome sentences are mostly filed as `prose` (F12) |

## Audit closures (`audit.md`)

| Row | Closure holds? |
| --- | --- |
| H1 | yes for the three guards it named (naming, structure, test-only items pass); but another guard target is red at HEAD (F1) |
| H2 | yes (ledger corrected) |
| H3 | yes - exact comparison to the Rust host's typed tables; the record comparison is a count, and every twin has 0 records |
| H4 | yes - `test_a_removed_native_binding_fails_the_gate` |
| M1 | partly - names, arity, `Option` parameters, fields and variants are compared; order is not (any permutation passes) and default values are not (F8) |
| M2 | yes - extras declared and held by `test_extras.py` |
| M3 | yes - `Session.statistics` is bound and tested (its values are not compared to the Rust host, only bounded) |
| M4 | yes - no `_FailureMap` in `src/`; failures come from real operations |
| L1 | yes |
| L2 | yes - no `format!("{x:?}")` match in `src/` |
| L3 | yes - per-checkout cache name in `conftest.py` |
| L4 | yes - `scan_visitor.rs:130` gates the permit on `piperine-python` |
| L5, L6, L7, L8 | yes - `test_python_edges.py` |
| L9 | yes - MD-89 in `STATE.md` |
| L10 | yes - no `KeywordOverrides` row in `long_functions.tsv` |
| L11 | yes - re-run here on a fresh CPython 3.11.18 venv |

## Full-suite runs

| Run | Result |
| --- | --- |
| `cargo test -p piperine --test book` | 364 passed, 0 failed (claim and inventory guards included) |
| `cargo test -p piperine-api -p piperine-cli -p piperine-python` | 481 passed in 15 targets, 0 failed (the CLI twins, `host`, `commands` and `piperine-python`'s Rust unit tests included) |
| `cargo test -p piperine-repository-guards` | 1 failed: `worklists::every_unnamed_test_has_exactly_one_verdict` (F1); every other test passes |
| `pytest tests/test_setup.py` | 3 passed |

## Findings

| Finding | Severity | Evidence | Fix | Closed |
| --- | --- | --- | --- | --- |
| F1. A repository guard is red at HEAD | High | `cargo test -p piperine-repository-guards --test worklists`: `every_unnamed_test_has_exactly_one_verdict` fails with 12 stale rows in `.specs/features/code-clarity/uncited_tests.tsv` (`py_init_*`, `check_writes_the_host_report_byte_for_byte`, `a_named_compiler_that_cannot_run_is_a_backend_error`, `a_language_diagnostic_has_its_code_file_line_excerpt_and_stage`, `the_selected_backend_is_the_flag_then_the_variable_then_the_key_then_rust`, `every_host_listing_selects_lines_inside_its_block`): 31a763506 cited them in `## Checks`. The proofs ran only `--test boundaries`, so this was not seen | delete the 12 rows; run the whole guards package at the gate | 574fa7723; C2 (guards group is the whole package) |
| F2. `py init --run NAME` with an unknown run does not list the available runs | Medium | spec Edge Cases: "WHEN `--run` names no run THEN the command SHALL fail with the available run names". Probe on `examples/rc`: `error: run \`nope\`: the project . has no such run`. `crates/piperine-cli/tests/commands/py.rs:226` asserts only the prefix `error: run \`nope\`` | name the runs (`op`, `step`) in the error; assert them in the test | 4adb6f1a7; C28 |
| F3. `py init` outside a project does not name the missing `Piperine.toml` | Medium | spec Edge Cases: "fail naming the missing `Piperine.toml`". Probe: `error: project .: the package failed with 1 error(s): E0170`. `py.rs:220` asserts only `error: project` | name `Piperine.toml` in the error; assert it | 4adb6f1a7; C28 |
| F4. The `time_resolution` alias test does not hold the alias | Medium | `test_session.py:91-98` asserts only that `session("step", time_resolution=1e-7)` opens and that both keys together are refused; a binding that dropped the value passes. Probe: the alias does give `resolution`'s result | compare a run with `time_resolution=x` to one with `resolution=x`, and to the default | 641e1ff1a; C5 |
| F5. No Python test holds the structured diagnostics | Medium | PYH-06.1 "multiple diagnostics retain their order and individual codes", PYH-06.2 "the exception SHALL carry structured source diagnostics": `Failure.diagnostics` is asserted in no test under `crates/piperine-python/tests/` (only the gate lists the attribute). Probe: two type errors give `[(E0180, 1, 25), (E0180, 1, 41)]`, correct | assert `diagnostics` (codes, order, file, line, column, excerpt) on a two-error source and on `type_error` | 3052641bf; C17, C18 |
| F6. A new Rust request key escapes the parity gate | Medium | `host_surface.tsv` excepts `RequestOverrides` whole ("request keys arrive as Python keywords"); `_shape_problems` compares fields of bound types only, and `src/request.rs:38` `KEYS` is a hand list. Adding a field to `RequestOverrides` fails no gate or test (PYH-16.3/16.4). Also `reltol`, `abstol`, `vntol`, `trtol`, `maxrounds`, `maxmicro`, `nodeset`, `simparam`, `streams` have no Python test (probed: all work) | compare `RequestOverrides`' public fields with the Python keys (the CLI-only four excepted by name); test that each key reaches the request | 9467b230f; C5, C9, C10 |
| F7. The API matrix does not check that the test calls the member | Low | `test_api_matrix.py:84` checks only that a function of that name exists; C21 claims "a real test that calls it". A row naming any existing test passes | require the test body to reference the member (AST), or narrow the claim | e18dc38b2; C21 |
| F8. The signature gate accepts reordered parameters and ignores default values | Low | `test_host_surface.py:365` `if python != wanted and sorted(python) != sorted(wanted)` passes a permutation; `_default_problems` compares the set of defaulted names only. C7 claims "the same parameters, defaults" | compare in order (positional), or state the reviewed reason; compare default values where Rust has them | b03d54250; C7 |
| F9. "The refused actions changed nothing" is vacuous for drives | Low | `test_host_actions.py:200-201`: the session has no valid stimulus, so its records are empty whatever the refusals did. Probe: refusals followed by one valid rise give exactly one `edge`/`tick` with the valid values | add a valid stimulus after the refusals and assert its records | 762510a18; C30 |
| F10. `params` accepts a Python `bool` as a number | Low | `params={"Step.r1.r": True}` opens with `r = 1.0`; the CLI's `--param Step.r1.r=true` is `E0802`, and `drive("level", True)` is refused (`E0802`). A Python-only acceptance (PYH-16.2) | refuse `bool` in `params` with P0010, as `drive` does; test it | e9e91bb6c; C5, PYH-16.2 |
| F11. The buck README's Python sketch is stale and not marked `host-iii` | Low | `examples/buck/README.md:98` "No such host exists yet for Python (B4)" — a Python host now exists; PYH-15.1 wants `host-iii` sketches marked deferred to `host-iii`. C34's "the README holds no Python example" skips this README | mark the sketch deferred to `host-iii` and drop the stale B4 sentence | d6d07dd8a; C34 |
| F12. Chapter 23's outcome sentences are filed as `prose` | Low | `tests/book/inventory.tsv`: 16 of 23 `host~` claims are `prose` (the guard's false-alarm verdict), among them outcome claims: host~cf9dc36f "A margin informs; it never fails a run", host~44f20c77 "The library never prints it by itself", host~a05cecec "A check that finds faults gives all of them", host~fde46ee9 (what is a `BackendError`), host~af78276c (`metadata()` before or after the run). PYH-15.2 binds listings, and these are listings' prose, so it is not a breach of the criterion; but it uses `prose` for true claims, which RE-03 does not allow. Probed: none is false; most are held by pytest tests that do not cite them | turn them into `holds` rows held the way `the_python_only_claims_are_held_by_the_installed_package_test` holds host~9820f291 | ec60dcacb; C35 |
| F13. Nothing holds that `pyo3` stays optional | Low | PYH-01.2 also covers `cargo build --workspace --all-targets` without Python tooling; that rests on `pyo3`/`piperine-api` being `optional` behind `python` (`crates/piperine-python/Cargo.toml`), which no guard reads (C2 holds only `default-members`) | a guard over the manifest: `pyo3` optional and enabled only by `python` | d2043f585; C2 |
| F15. spec.md has no `**Approved**:` line in the user's words | Low | `validate_verification.py` refuses: spec.md line 3 says "Refined draft" and lists approvals per decision, but carries no `**Approved**: <date> - user: "<words>"` line (tasks.md has one, 2026-12-03). Several rows of `## Assumptions` are still "Proposed" | the orchestrator records the user's approval of the spec in their words, or asks for it; a Verifier cannot write it | 0a291ad80 (recorded by the orchestrator); spec.md Approved line |
| F14. The run-selection tests cannot tell `op` from `step` | Low | `test_session.py:28-33` and `:69-74` assert `top` and `backend`, the same for both runs of `examples/rc`; a binding that ignored the name would pass (other tests that run `step` would fail) | assert the selected analysis (for example the table's columns, or a run-specific key) | 641e1ff1a; C4 |
| R1. A test of the Book claims errors, instead of skipping, without Matplotlib | Low | `crates/piperine-python/tests/test_book.py` `test_the_host_chapter_outcome_claims_hold` runs `import matplotlib` unconditionally, so a lane without the `plot` extra errors there (the CPython 3.11 no-extras lane of round 1 would). `test_plot.py` and `test_dataframes.py` use `pytest.importorskip` for the same extras | hold host~e526b25f in `test_plot.py` (which already skips without the extra), or `importorskip` in this test | afa0301fb: the plot claim host~e526b25f moved to test_plot.py (importorskip); C33 |
| R2. The buck repin's stated evidence does not cover the rows that moved | Low | b3abcd893's message says the ngspice buck parity targets keep the move inside parity tolerance. No buck target compares the `startup` run with ngspice, and the 0.75 % soft-start move is above `TRAN_VOLTAGE`'s 1e-3. The regulated rows do stay inside the analytic SPEC §2 bound | the user accepts the repin on the analytic bound, or a reference for the soft-start ramp is added; correct the justification | 9adf149dc (no code change). Noted in contract.md: the regulated rows stay within SPEC section 2 (0.8 V +- 10 mV, checked by `buck_closed_loop`); the soft-start rows that moved (up to 0.75 %) have no ngspice or analytic reference; repinning them is pending the user's Book review |
