# long-run proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 67 pass, 5 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run step / test the_observer_is_called_once_per_accepted_step_in_time_order ... ok` | pass |
| C2 | `run step / test each_observed_step_holds_the_values_of_the_kept_step ... ok` | pass |
| C3 | `run step / test a_transient_observes_its_start_and_every_accepted_step ... ok` | pass |
| C4 | `run step / test a_resumed_transient_observes_its_start ... ok` | pass |
| C5 | `run step / test the_sink_has_every_observation_up_to_the_step_before_the_observer ... ok` | pass |
| C6 | `run step / test a_rejected_or_retaken_attempt_is_never_observed ... ok` | pass |
| C7 | `run step / test without_an_observer_the_result_and_the_sink_stream_are_unchanged ... ok` | pass |
| C8 | `run step / test keep_last_holds_only_the_last_step_with_its_reentry_state ... ok` | pass |
| C9 | `run step / test reentry_from_the_kept_step_equals_reentry_from_a_full_run ... ok` | pass |
| C10 | `run step / test the_default_keeps_every_accepted_step ... ok` | pass |
| C11 | `run grid / test a_gridless_transient_equals_the_table_of_a_run_that_kept_every_step ... ok` | pass |
| C12 | `run apilib / test recorder::tests::a_from_past_the_start_drops_the_start_row ... ok` | pass |
| C13 | `run grid / test a_printed_signal_with_no_value_fails_before_the_first_step ... ok` | pass |
| C14 | `run apilib / test session::tests::a_transient_keeps_only_the_last_step ... ok` | pass |
| C15 | `run memory / test a_run_ten_times_longer_at_equal_rows_holds_no_more_memory ... ok` | pass |
| C16 | `run apilib / test recorder::tests::grid_rows_run_from_the_first_multiple_not_before_from_to_stop ... ok` | pass |
| C17 | `run grid / test a_gridded_run_with_from_starts_at_the_first_multiple_not_before_it ... ok` | pass |
| C18 | `run apilib / test recorder::tests::a_real_column_is_bit_equal_to_on_grid ... ok` | pass |
| C19 | `run apilib / test recorder::tests::a_row_on_an_accepted_step_takes_its_value ... ok` | pass |
| C20 | `run apilib / test recorder::tests::a_discrete_column_holds_the_value_after_the_last_instant ... ok` | pass |
| C21 | `run apilib / test recorder::tests::each_grid_row_is_made_when_its_step_arrives ... ok` | pass |
| C22 | `run apilib / test recorder::tests::a_row_past_the_last_step_fails ... ok` | pass |
| C23 | `run run / test a_transient_that_ends_before_its_stop_fails_for_table_csv_and_plot ... ok` | **no test ran** |
| C24 | `run grid / test the_gridded_tran_rc_is_bit_equal_to_on_grid_on_both_backends ... ok` | pass |
| C25 | `run apilib / test recorder::tests::a_discrete_column_that_changes_only_at_steps_equals_on_grid ... ok` | pass |
| C26 | `run apilib / test recorder::tests::a_change_between_two_steps_reaches_the_rows_after_it ... ok` | pass |
| C27 | `run grid / test a_counter_that_changes_between_analog_steps_is_exact_on_the_grid ... ok` | pass |
| C28 | `run clilib / test every_run_key_has_its_flag ... ok` | pass |
| C29 | `run grid / test a_run_table_and_flags_give_equal_tables ... ok` | pass |
| C30 | `run bucklong / test the_whole_start_is_60001_rows_on_a_10_nanoseconds_grid ... ok` | pass |
| C31 | `run bucklong / test every_check_of_the_whole_start_passes ... ok` | pass |
| C32 | `run bucklong / test the_overshoot_is_within_15_millivolts ... ok` | pass |
| C33 | `run bucklong / test the_output_settles_into_10_millivolts_within_the_ramp_window ... ok` | pass |
| C34 | `run bucklong / test the_start_ends_in_regulation_with_power_good ... ok` | pass |
| C35 | `run bucklong / test the_ripple_is_within_10_millivolts_peak_to_peak ... ok` | pass |
| C36 | `run bucklong / test the_whole_start_stays_under_one_gibibyte ... ok` | pass |
| C37 | `run bucklong / test the_wall_time_and_the_peak_are_reported ... ok` | pass |
| C38 | `run buck / test startup_prints_the_whole_start_on_its_grid ... ok` | pass |
| C39 | `run buck / test piperine_test_passes_on_the_buck ... ok` | pass |
| C40 | `run twins / test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok` | pass |
| C41 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok` | pass |
| C42 | `run parity / test tran_rc ... ok` | pass |
| C43 | `run baseline / test parity_rc_transient ... ok` | pass |
| C44 | `git diff --quiet a5f23ea4 -- crates/piperine-parity/src crates/piperine-parity/tests/parity_op.rs crates/piper` | **fail** |
| C45 | `run paritygrid / tran_rc grid on rust: 100 rows matched` | pass |
| C46 | `run paritygrid / tran_rc on rust: 100 pairs` | pass |
| C47 | `run paritygrid / test a_skipped_reference_still_runs_the_twin ... ok` | pass |
| C48 | `run apilib / test verdict::tests::a_verdict_counts_checks_and_keeps_only_the_failed_as_they_arrive ... ok` | pass |
| C49 | `run commands / test test_prints_pass_with_the_check_count ... ok` | pass |
| C50 | `run commands / test test_prints_fail_and_the_failing_records ... ok` | pass |
| C51 | `run apilib / test verdict::tests::a_record_of_another_stream_never_decides ... ok` | pass |
| C52 | `run options / test a_plot_of_a_gridded_run_draws_its_rows ... ok` | pass |
| C53 | `run options / test a_plot_of_a_gridless_run_draws_every_accepted_step ... ok` | pass |
| C54 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C55 | `run clibook_book_buck / test the_buck_block_is_what_the_binary_prints ... ok` | **fail** |
| C56 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C57 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C58 | `run suite / test repository_records::the_buck_readme_says_how_to_run_it ... ok` | pass |
| C59 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C60 | `run apilib / test recorder::tests::a_print_step_past_stop_gives_the_row_at_zero ... ok` | pass |
| C61 | `run apilib / test recorder::tests::a_row_within_rounding_of_the_last_step_takes_its_values ... ok` | pass |
| C62 | `run apilib / test recorder::tests::a_change_within_rounding_of_a_row_counts_at_it ... ok` | pass |
| C63 | `run apilib / test recorder::tests::an_unknown_net_value_is_an_unknown_cell ... ok` | **no test ran** |
| C64 | `run apilib / test recorder::tests::a_real_typed_net_is_held_not_interpolated ... ok` | pass |
| C65 | `run apilib / test recorder::tests::a_net_that_changed_unobserved_fails_naming_it ... ok` | pass |
| C66 | `run apilib / test recorder::tests::a_signal_named_twice_gives_two_equal_columns ... ok` | pass |
| C67 | `run analyses / test a_transient_has_one_row_per_accepted_step ... ok` | pass |
| C68 | `run probes / test a_probe_with_no_value_in_the_circuit_is_a_failure_naming_it ... ok` | pass |
| Run clibook_book_buck | `cargo test -p piperine-cli --test book_buck` | **fail** - exit 101 |
| Build | `cargo build -p piperine-solver -p piperine-api -p piperine -p piperine-cli -p piperine-parity --all-targets 2>` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries` | pass |

## Output

`Run step` - exit 0

```
test step_observer::the_sink_has_every_observation_up_to_the_step_before_the_observer ... ok
test step_observer::keep_last_refuses_device_state_recording ... ok
test step_observer::the_observer_is_called_once_per_accepted_step_in_time_order ... ok
test step_observer::the_default_keeps_every_accepted_step ... ok
test step_observer::a_resumed_transient_observes_its_start ... ok
test step_observer::keep_last_holds_only_the_last_step_with_its_reentry_state ... ok
test step_observer::a_transient_observes_its_start_and_every_accepted_step ... ok
test step_observer::reentry_from_the_kept_step_equals_reentry_from_a_full_run ... ok
test step_observer::each_observed_step_holds_the_values_of_the_kept_step ... ok
test step_observer::without_an_observer_the_result_and_the_sink_stream_are_unchanged ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 103 filtered out; finished in 0.03s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run grid` - exit 0

```
running 6 tests
test grid::a_printed_signal_with_no_value_fails_before_the_first_step ... ok
test grid::a_counter_that_changes_between_analog_steps_is_exact_on_the_grid ... ok
test grid::a_run_table_and_flags_give_equal_tables ... ok
test grid::a_gridded_run_with_from_starts_at_the_first_multiple_not_before_it ... ok
test grid::a_gridless_transient_equals_the_table_of_a_run_that_kept_every_step ... ok
test grid::the_gridded_tran_rc_is_bit_equal_to_on_grid_on_both_backends ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 20 filtered out; finished in 5.05s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/records/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/63d2c8e8c034f3fa/out/records-63d2c8e8c034f3fa)
```

`Run apilib` - exit 0

```
test table::tests::continuous_is_interpolated_and_discrete_is_held ... ok
test table::tests::roots_list_poles_then_zeros ... ok
test verdict::tests::a_fatal_record_fails_the_verdict_with_its_message ... ok
test verdict::tests::a_finish_record_does_not_fail_the_verdict ... ok
test verdict::tests::a_negative_margin_does_not_fail ... ok
test verdict::tests::a_record_of_another_stream_never_decides ... ok
test verdict::tests::a_verdict_counts_checks_and_keeps_only_the_failed_as_they_arrive ... ok
test verdict::tests::only_a_false_pass_fails_a_check ... ok
test verdict::tests::the_last_record_of_each_target_is_kept_in_first_seen_order ... ok
test session::tests::set_at_refuses_a_structural_param_after_the_start_before_the_run ... ok

test result: ok. 79 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/70504ba1e17960f1/out/piperine_api-70504ba1e17960f1)
```

`Run memory` - exit 0

```
running 1 test
test memory::a_run_ten_times_longer_at_equal_rows_holds_no_more_memory ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 2.11s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/memory/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/379e838520bc8109/out/memory-379e838520bc8109)
```

`Run run` - exit 0

```
test run::an_option_cell_prints_none_or_the_value ... ok
test run::the_project_flag_uses_that_directory_and_never_searches ... ok
test run::a_fatal_run_prints_its_message_and_exits_1 ... ok
test run::run_of_a_top_with_a_node_port_is_e0810 ... ok
test run::number_widths_print_exactly_in_every_format ... ok
test run::an_array_of_carriers_prints_by_element_and_whole_in_every_format ... ok
test run::run_prints_the_fatal_line_and_exits_1 ... ok
test run::records_stay_when_the_analysis_fails ... ok
test run::param_of_an_integer_from_the_command_line_reads_from_the_start ... ok
test run::stdout_is_the_same_from_two_caches_and_two_directories ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 14.83s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run clilib` - exit 0

```
test render::json::tests::the_absent_cell_is_null ... ok
test render::table::tests::a_table_is_left_aligned_two_spaces_no_trailing_space ... ok
test render::svg::tests::one_path_per_signal_with_its_name_and_a_legend ... ok
test cli::tests::a_param_is_kept_as_text_for_its_type ... ok
test render::svg::tests::the_same_plot_is_the_same_bytes ... ok
test render::svg::tests::each_axis_has_ticks_labels_and_a_title ... ok
test cli::tests::a_nodeset_flag_without_equals_exits_2 ... ok
test cli::tests::every_command_is_built ... ok
test cli::tests::every_run_key_has_its_flag ... ok
test render::diagnostic::tests::a_diagnostic_has_code_file_line_and_excerpt ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.16s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/347f65d050084153/out/piperine_cli-347f65d050084153)
```

`Run bucklong` - exit 0

```
test the_wall_time_and_the_peak_are_reported ... ok
test every_check_of_the_whole_start_passes ... ok
test the_whole_start_takes_at_most_300000_steps ... ok
test the_whole_start_stays_under_one_gibibyte ... ok
test the_start_ends_in_regulation_with_power_good ... ok
test the_statistics_of_the_whole_start_are_reported ... ok
test the_whole_start_is_60001_rows_on_a_10_nanoseconds_grid ... ok
test the_output_settles_into_10_millivolts_within_the_ramp_window ... ok
test the_ripple_is_within_10_millivolts_peak_to_peak ... ok
test the_overshoot_is_within_15_millivolts ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 20.21s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/buck_long.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/79100ceedb318edb/out/buck_long-79100ceedb318edb)
```

`Run buck` - exit 0

```
running 8 tests
test the_buck_has_its_bench_and_two_runs ... ok
test idle_keeps_the_mode_off ... ok
test the_buck_runs_print_at_most_16_lines ... ok
test startup_prints_the_whole_start_on_its_grid ... ok
test startup_ends_with_the_reference_at_128 ... ok
test startup_ends_within_3_millivolts_of_0_8_volts ... ok
test piperine_test_passes_on_the_buck ... ok
test startup_prints_no_failed_check ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 37.15s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/buck.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/1d93f3f99a4995bc/out/buck-1d93f3f99a4995bc)
```

`Run twins` - exit 0

```
running 6 tests
test the_three_op_twins_run_on_both_backends ... ok
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_two_backends_print_the_same_bytes ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 20.94s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run parity` - exit 0

```
test backends::both_backends_agree_on_the_core_circuits ... ok
test tran::tran_floor ... ok
test tran::tran_jump ... ok
test tran::tran_dq ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::uic_rc ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::tran_rc ... ok
test deviation::the_table_covers_every_twin has been running for over 60 seconds
test deviation::the_table_covers_every_twin ... ok

test result: ok. 57 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 67.61s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run baseline` - exit 0

```
running 6 tests
test parity_divider_op_dc ... ok
test parity_digital_scheduler_snapshot ... ok
test parity_mixed_signal_dc_settle ... ok
test parity_diode_dc_point ... ok
test parity_rlc_ac_resonant_peak ... ok
test parity_rc_transient ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/parity_baseline.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/13ffaf08b56d1f87/out/parity_baseline-13ffaf08b56d1f87)
```

`Run paritygrid` - exit 0

```
running 3 tests
SKIP tran_rc: ngspice comparison disabled by PIPERINE_NGSPICE=skip
tran_rc on interp: 100 pairs, largest |v(out)| deviation from ngspice 8.60249613218178e-5 V
tran_rc grid on interp: 100 rows matched
tran_rc grid on rust: 100 rows matched
test grid::the_grid_of_tran_rc_has_a_row_at_every_time_ngspice_exports ... ok
test grid::a_skipped_reference_still_runs_the_twin ... ok
tran_rc on rust: 100 pairs, largest |v(out)| deviation from ngspice 8.60249613218178e-5 V
test grid::tran_rc_on_the_grid_agrees_with_ngspice ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 2.75s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run commands` - exit 0

```
test commands::test_prints_target_margins_after_the_run_line ... ok
test commands::a_second_build_is_cached_and_compiles_nothing ... ok
test commands::test_prints_fail_and_the_failing_records ... ok
test commands::build_prints_one_line_per_run ... ok
test commands::test_prints_pass_with_the_check_count ... ok
test commands::the_last_line_counts_and_the_exit_code_follows ... ok
test commands::a_new_project_checks_runs_and_tests ... ok
test commands::test_runs_every_run_or_the_named_ones ... ok
test commands::clean_cache_removes_the_compiled_cache ... ok
test commands::verbose_prints_a_source_path_that_exists ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 64 filtered out; finished in 14.08s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run options` - exit 0

```
test options::plot_writes_an_svg_and_prints_wrote ... ok
test options::records_go_to_the_file_as_json_lines_and_not_to_stdout ... ok
test options::csv_writes_the_table_and_prints_wrote ... ok
test options::a_passing_check_is_hidden_a_failing_one_shown_and_all_checks_shows_both ... ok
test options::simparam_flag_is_repeatable_and_a_non_number_is_p0010 ... ok
test options::the_divider_with_second_resistance_at_one_kiloohm_gives_5 ... ok
test options::a_relative_output_path_is_under_the_project ... ok
test options::the_stream_flag_keeps_only_that_stream ... ok
test options::a_long_transient_at_the_default_resolution_lands_its_crossings ... ok
test options::a_param_is_checked_at_equality_and_against_the_others ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 87 filtered out; finished in 12.73s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_chapter_shows_the_session_options ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 35.99s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run clibook_book_buck` - exit 101

```
5.985000e-4  128                         Regulate      8.034380e-1
5.990000e-4  128                         Regulate      8.033096e-1
5.995000e-4  128                         Regulate      8.029870e-1
6.000000e-4  128                         Regulate      8.024729e-1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    the_buck_block_is_what_the_binary_prints

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 17.04s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book_buck.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b263a1929a0551ee/out/book_buck-b263a1929a0551ee)
error: test failed, to rerun pass `-p piperine-cli --test book_buck`
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.21s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run suite` - exit 0

```
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::no_disabled_test_code ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test test_code::no_test_support_is_shared_by_path ... ok
test test_code::no_allow_in_test_code ... ok
test target_plan::no_crate_has_more_targets_than_its_plan ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok
test suite_report::the_suite_report_has_before_and_after ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.00s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run analyses` - exit 0

```
test analyses::sensitivity_with_respect_to_naming_nothing_is_e0801 ... ok
test analyses::pss_on_a_grid_gives_the_grid_rows ... ok
test analyses::tf_input_must_be_a_voltage_source ... ok
test analyses::the_rc_corner_is_minus_3_db_and_minus_45_degrees ... ok
test analyses::params_are_set_in_order_table_then_flags ... ok
test analyses::pss_starts_its_orbit_at_tstab ... ok
test analyses::the_divider_mid_is_7_5_on_both_backends ... ok
test analyses::the_diode_sweep_has_37_rows ... ok
test analyses::the_rc_step_follows_one_minus_exp_on_both_backends ... ok
test analyses::a_where_holds_at_equality_and_reads_the_other_params ... ok

test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 13.35s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/analyses/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/32ac21a814f871cd/out/analyses-32ac21a814f871cd)
```

`Run probes` - exit 0

```
running 8 tests
test probes::a_column_is_named_by_the_full_path ... ok
test probes::a_merged_node_is_printed_as_the_node_that_survives ... ok
test probes::a_node_a_net_and_a_flow_resolve_relative_or_full ... ok
test probes::a_signal_printed_twice_is_two_columns ... ok
test probes::the_default_is_the_tops_own_signals_in_order ... ok
test probes::an_entry_that_names_nothing_is_e0801_before_any_analysis ... ok
test probes::a_node_a_flow_and_a_net_resolve_to_their_columns ... ok
test probes::a_probe_with_no_value_in_the_circuit_is_a_failure_naming_it ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 2.33s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`git diff --quiet a5f23ea4 -- crates/piperine-parity/src crates/piperine-parity/tests/parity_op.rs crates/piper` - exit 1

```
(no output)
```
