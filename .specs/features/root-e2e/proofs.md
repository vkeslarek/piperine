# root-e2e proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 38 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run inventory / test every_block_of_the_book_has_one_row ... ok` | pass |
| C2 | `run inventory / test every_row_names_an_existing_test ... ok` | pass |
| C3 | `run inventory / test the_guard_names_a_block_without_a_row_and_a_row_naming_no_test ... ok` | pass |
| C4 | `run inventory / test run_rows_name_tests_that_run_their_model ... ok` | pass |
| C5 | `run welcome / test the_rc_step_charges_as_the_book_says ... ok` | pass |
| C6 | `run inventory / test refused_rows_name_tests_that_expect_their_refusal ... ok` | pass |
| C7 | `run inventory / test refused_rows_and_gaps_section_11_agree ... ok` | pass |
| C8 | `run errors / test a_refusal_that_runs_fails_naming_its_row ... ok` | pass |
| C9 | `run claims / test every_value_sentence_has_a_claim_row ... ok` | pass |
| C10 | `run claims / test holding_claims_name_root_tests_that_cite_them ... ok` | pass |
| C11 | `run claims / test every_claim_row_is_a_sentence_of_its_chapter ... ok` | pass |
| C12 | `run claims / test the_detector_flags_a_value_a_code_and_an_outcome ... ok` | pass |
| C13 | `run corpus / test every_twin_has_its_files_in_one_scenario_directory ... ok` | pass |
| C14 | `run corpus / test tests_ngspice_holds_no_twin ... ok` | pass |
| C15 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_move ... ok` | pass |
| C16 | `env -u PIPERINE_NGSPICE cargo test -p piperine-parity --test parity` | pass |
| C17 | `git diff --quiet $(git merge-base HEAD origin/main) -- crates/piperine-parity/src/contract.rs crates/piperine-` | pass |
| C18 | `run scenarios / test every_twin_has_a_scenario_test ... ok` | pass |
| C19 | `run scenarios / test divider ... ok` | pass |
| C20 | `run scenarios / test tran_rc ... ok` | pass |
| C21 | `run scenarios / SKIP divider: ngspice comparison disabled by PIPERINE_NGSPICE=skip` | pass |
| C22 | `run scenarios / test each_scenario_runs_in_a_directory_of_its_own ... ok` | pass |
| C23 | `run inventory / test a_model_across_blocks_names_one_test ... ok` | pass |
| C24 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C25 | `run corpus / test a_scenario_with_benches_holds_a_manifest ... ok` | pass |
| C26 | `run inventory / test no_block_row_is_pending ... ok` | pass |
| C27 | `run claims / test no_claim_row_is_pending ... ok` | pass |
| C28 | `run hygiene / test the_root_manifest_names_its_test_targets ... ok` | pass |
| C29 | `run hygiene / test root_targets_match_the_naming_rule ... ok` | pass |
| C30 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C31 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C33 | `run inventory / test every_gaps_row_names_its_owner ... ok` | pass |
| C34 | `run inventory / test disputed_rows_are_listed_for_the_user ... ok` | pass |
| C35 | `run inventory / test no_row_diverges ... ok` | pass |
| C32 | `run paritylib / test corpus::tests::a_name_in_two_scenarios_is_refused ... ok` | pass |
| Build | `cargo build -p piperine -p piperine-parity -p piperine-cli -p piperine-api --all-targets 2>&1 / tee /dev/stder` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries workspace_shape::` | pass |

## Output

`Run inventory` - exit 0

```
test inventory_guard::run_rows_name_tests_that_run_their_model ... ok
test inventory_guard::every_row_names_an_existing_test ... ok
test inventory_guard::the_book_uses_no_removed_name ... ok
test inventory_guard::the_book_reads_every_block ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 0.11s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 18 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run welcome` - exit 0

```
test welcome::the_delayed_bench_steps_at_one_microsecond ... ok
test welcome::the_rc_step_charges_as_the_book_says ... ok
test welcome::adding_or_removing_an_emit_gives_the_same_waveforms ... ok
test welcome::the_status_paragraph_lists_what_is_still_refused_and_one_item_runs ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 345 filtered out; finished in 12.60s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 18 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run errors` - exit 0

```
test errors::the_worked_sample_hold_is_refused_with_its_three_codes ... ok
test errors::a_refusal_that_runs_fails_naming_its_row ... ok
test errors::e0503_is_a_singular_solve_that_names_the_node_or_the_branches ... ok
test errors::the_three_fixes_make_the_worked_example_elaborate ... ok

test result: ok. 48 passed; 0 failed; 0 ignored; 0 measured; 310 filtered out; finished in 6.30s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 18 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run claims` - exit 0

```
test claims_guard::no_claim_row_is_pending ... ok
test claims_guard::holding_claims_name_root_tests_that_cite_them ... ok
test claims_guard::every_value_sentence_has_a_claim_row ... ok
test claims_guard::every_claim_row_is_a_sentence_of_its_chapter ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 351 filtered out; finished in 2.92s


running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 18 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run corpus` - exit 0

```
running 8 tests
test corpus::tests_ngspice_holds_no_twin ... ok
test corpus::the_guards_report_planted_text ... ok
test corpus::no_parity_target_compares_against_a_literal ... ok
test corpus::a_literal_tolerance_in_a_parity_target_is_reported ... ok
test corpus::the_layout_guards_report_planted_trees ... ok
test corpus::a_scenario_with_benches_holds_a_manifest ... ok
test corpus::every_twin_has_its_files_in_one_scenario_directory ... ok
test corpus::every_twin_has_a_circuit_and_a_test ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run twins` - exit 0

```
running 6 tests
test the_three_op_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.73s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run scenarios` - exit 0

```
temp_res on rust: 1 points through piperine::, largest deviation from ngspice 4.477611943443094e-7
test temp_res ... ok
tran_dq on rust: 100 points through piperine::, largest deviation from ngspice 6.100109293155631e-5
test tran_dq ... ok
tran_jump on rust: 20 points through piperine::, largest deviation from ngspice 0e0
test tran_jump ... ok
uic_rc on rust: 100 points through piperine::, largest deviation from ngspice 2.580728838754709e-4
test uic_rc ... ok
tran_rc on rust: 100 points through piperine::, largest deviation from ngspice 8.60249613218178e-5
test tran_rc ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 18.95s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/scenarios.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/d6df6d50269e217a/out/scenarios-d6df6d50269e217a)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_chapter_shows_the_session_options ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 36.09s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run hygiene` - exit 0

```
test suite_hygiene::root_targets_match_the_naming_rule ... ok
test suite_hygiene::no_msl_file_uses_a_removed_form ... ok
test suite_hygiene::no_source_uses_a_removed_unknown_form ... ok
test suite_hygiene::every_integration_target_declares_its_scope ... ok
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::no_disabled_test_code ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; finished in 2.22s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.27s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run paritylib` - exit 0

```
test golden::tests::an_export_is_found_with_or_without_data_suffix ... ok
test waveform::tests::a_time_outside_the_result_is_none ... ok
test scenario::trace::tests::settled_into_is_the_first_row_from_which_every_row_stays_inside ... ok
test scenario::stimulus::tests::a_ramp_sets_once_per_equal_step_and_ends_on_its_target ... ok
test scenario::trace::tests::between_keeps_half_open_windows_and_an_empty_window_panics_naming_it ... ok
test scenario::run::tests::a_failed_run_is_kept_as_its_message_and_the_others_still_run ... ok
test scenario::run::tests::each_run_builds_in_its_own_directory ... ok
test scenario::stimulus::tests::a_refused_action_is_returned_naming_it ... ok
test scenario::run::tests::a_completed_run_keeps_every_record_in_delivery_order ... ok
test scenario::stimulus::tests::a_stimulus_is_applied_to_the_session_and_its_drives_and_sets_land ... ok

test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.91s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/31627c12650abb92/out/piperine_parity-31627c12650abb92)
```

`env -u PIPERINE_NGSPICE cargo test -p piperine-parity --test parity` - exit 0

```
test backends::both_backends_agree_on_the_core_circuits ... ok
test tran::tran_dq ... ok
test tran::tran_jump ... ok
test tran::tran_floor ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::uic_rc ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::tran_rc ... ok
test deviation::the_table_covers_every_twin has been running for over 60 seconds
test deviation::the_table_covers_every_twin ... ok

test result: ok. 57 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 65.80s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`git diff --quiet $(git merge-base HEAD origin/main) -- crates/piperine-parity/src/contract.rs crates/piperine-` - exit 0

```
(no output)
```
