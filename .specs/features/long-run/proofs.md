# long-run proofs

**HEAD**: 46237e1ec
**Tree**: clean
**Shell**: /bin/sh
**Result**: 71 pass, 0 fail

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
| C23 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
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
| C44 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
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
| C55 | `run clibook_book_buck / test the_buck_block_is_what_the_binary_prints ... ok` | pass |
| C56 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C57 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C58 | `run suite / test repository_records::the_buck_readme_says_how_to_run_it ... ok` | pass |
| C59 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C60 | `run apilib / test recorder::tests::a_print_step_past_stop_gives_the_row_at_zero ... ok` | pass |
| C61 | `run apilib / test recorder::tests::a_row_within_rounding_of_the_last_step_takes_its_values ... ok` | pass |
| C62 | `run apilib / test recorder::tests::a_change_within_rounding_of_a_row_counts_at_it ... ok` | pass |
| C63 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C64 | `run apilib / test recorder::tests::a_real_typed_net_is_held_not_interpolated ... ok` | pass |
| C65 | `run apilib / test recorder::tests::a_net_that_changed_unobserved_fails_naming_it ... ok` | pass |
| C66 | `run apilib / test recorder::tests::a_signal_named_twice_gives_two_equal_columns ... ok` | pass |
| C67 | `run analyses / test a_transient_has_one_row_per_accepted_step ... ok` | pass |
| C68 | `run probes / test a_probe_with_no_value_in_the_circuit_is_a_failure_naming_it ... ok` | pass |
| Build | `cargo build -p piperine-solver -p piperine-api -p piperine -p piperine-cli -p piperine-parity --all-targets 2>` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries` | pass |

## Output

`Run step` - exit 0

```
   Compiling py_literal v0.4.0
   Compiling faer-traits v0.23.2
   Compiling npyz v0.8.4
   Compiling tracing v0.1.44
   Compiling private-gemm-x86 v0.1.20
   Compiling nano-gemm v0.1.3
   Compiling thiserror-impl v2.0.18
   Compiling thiserror v2.0.18
   Compiling faer v0.23.2
   Compiling tracing-subscriber v0.3.23
   Compiling piperine-analog-solver v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-analog-solver)
   Compiling piperine-solver v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-solver)
   Compiling piperine-device-fixtures v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-device-fixtures)
    Finished `test` profile [unoptimized] target(s) in 44.67s
     Running tests/transient/main.rs (/var/tmp/piperine-target-main/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run grid` - exit 0

```
running 6 tests
test grid::a_counter_that_changes_between_analog_steps_is_exact_on_the_grid ... ok
test grid::a_gridded_run_with_from_starts_at_the_first_multiple_not_before_it ... ok
test grid::a_printed_signal_with_no_value_fails_before_the_first_step ... ok
test grid::a_gridless_transient_equals_the_table_of_a_run_that_kept_every_step ... ok
test grid::a_run_table_and_flags_give_equal_tables ... ok
test grid::the_gridded_tran_rc_is_bit_equal_to_on_grid_on_both_backends ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 20 filtered out; finished in 5.71s

   Compiling piperine-heap-fixtures v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-heap-fixtures)
   Compiling piperine-api v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-api)
    Finished `test` profile [unoptimized] target(s) in 0.69s
     Running tests/records/main.rs (/var/tmp/piperine-target-main/debug/build/piperine-api/63d2c8e8c034f3fa/out/records-63d2c8e8c034f3fa)
```

`Run apilib` - exit 0

```
test table::tests::roots_list_poles_then_zeros ... ok
test verdict::tests::a_fatal_record_fails_the_verdict_with_its_message ... ok
test verdict::tests::a_finish_record_does_not_fail_the_verdict ... ok
test verdict::tests::a_negative_margin_does_not_fail ... ok
test verdict::tests::a_record_of_another_stream_never_decides ... ok
test verdict::tests::a_verdict_counts_checks_and_keeps_only_the_failed_as_they_arrive ... ok
test verdict::tests::only_a_false_pass_fails_a_check ... ok
test verdict::tests::the_last_record_of_each_target_is_kept_in_first_seen_order ... ok
test session::tests::set_at_refuses_a_structural_param_after_the_start_before_the_run ... ok

test result: ok. 88 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s

   Compiling piperine-api v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-api)
    Finished `test` profile [unoptimized] target(s) in 2.08s
     Running unittests src/lib.rs (/var/tmp/piperine-target-main/debug/build/piperine-api/70504ba1e17960f1/out/piperine_api-70504ba1e17960f1)
```

`Run memory` - exit 0

```
running 1 test
test memory::a_run_ten_times_longer_at_equal_rows_holds_no_more_memory ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 1.99s

   Compiling piperine-api v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-api)
    Finished `test` profile [unoptimized] target(s) in 0.40s
     Running tests/memory/main.rs (/var/tmp/piperine-target-main/debug/build/piperine-api/379e838520bc8109/out/memory-379e838520bc8109)
```

`Run ledger` - exit 0

```
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.32s

   Compiling proc-macro2 v1.0.106
   Compiling quote v1.0.46
   Compiling libc v0.2.186
   Compiling syn v2.0.118
   Compiling getrandom v0.4.3
   Compiling once_cell v1.21.4
   Compiling tempfile v3.27.0
   Compiling piperine-repository-guards v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-repository-guards)
    Finished `test` profile [unoptimized] target(s) in 9.67s
     Running tests/proof_ledger.rs (/var/tmp/piperine-target-main/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run clilib` - exit 0

```
test render::svg::tests::one_path_per_signal_with_its_name_and_a_legend ... ok
test render::svg::tests::the_same_plot_is_the_same_bytes ... ok
test render::table::tests::a_table_is_left_aligned_two_spaces_no_trailing_space ... ok
test render::diagnostic::tests::a_diagnostic_has_code_file_line_and_excerpt ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.16s

   Compiling strsim v0.11.1
   Compiling anstyle v1.0.14
   Compiling clap_lex v1.1.0
   Compiling clap_builder v4.6.0
   Compiling clap v4.6.1
   Compiling piperine-cli v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-cli)
    Finished `test` profile [unoptimized] target(s) in 3.45s
     Running unittests src/lib.rs (/var/tmp/piperine-target-main/debug/build/piperine-cli/347f65d050084153/out/piperine_cli-347f65d050084153)
```

`Run bucklong` - exit 0

```
test the_output_settles_into_10_millivolts_within_the_ramp_window ... ok
test the_overshoot_is_within_15_millivolts ... ok
test the_start_ends_in_regulation_with_power_good ... ok
test the_statistics_of_the_whole_start_are_reported ... ok
test the_wall_time_and_the_peak_are_reported ... ok
test the_whole_start_is_60001_rows_on_a_10_nanoseconds_grid ... ok
test the_whole_start_stays_under_one_gibibyte ... ok
test the_whole_start_takes_at_most_300000_steps ... ok
test the_ripple_is_within_10_millivolts_peak_to_peak ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 20.14s

   Compiling piperine-api v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-api)
    Finished `test` profile [unoptimized] target(s) in 1.07s
     Running tests/buck_long.rs (/var/tmp/piperine-target-main/debug/build/piperine-api/79100ceedb318edb/out/buck_long-79100ceedb318edb)
```

`Run buck` - exit 0

```
running 8 tests
test idle_keeps_the_mode_off ... ok
test startup_ends_with_the_reference_at_128 ... ok
test startup_ends_within_3_millivolts_of_0_8_volts ... ok
test piperine_test_passes_on_the_buck ... ok
test startup_prints_the_whole_start_on_its_grid ... ok
test the_buck_has_its_bench_and_two_runs ... ok
test the_buck_runs_print_at_most_16_lines ... ok
test startup_prints_no_failed_check ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 37.84s

   Compiling piperine-cli v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-cli)
    Finished `test` profile [unoptimized] target(s) in 0.87s
     Running tests/buck.rs (/var/tmp/piperine-target-main/debug/build/piperine-cli/1d93f3f99a4995bc/out/buck-1d93f3f99a4995bc)
```

`Run twins` - exit 0

```
running 6 tests
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test the_three_op_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.32s

   Compiling piperine-cli v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-cli)
    Finished `test` profile [unoptimized] target(s) in 0.34s
     Running tests/twins.rs (/var/tmp/piperine-target-main/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run parity` - exit 0

```
test tran::delay_tline ... ok
test tran::tran_clipper ... ok
test tran::tran_corner ... ok
test tran::tran_dq ... ok
test tran::tran_floor ... ok
test tran::tran_jump ... ok
test tran::tran_rc ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::uic_rc ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok

test result: ok. 57 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 68.62s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/parity/main.rs (/var/tmp/piperine-target-main/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run baseline` - exit 0

```
running 6 tests
test parity_digital_scheduler_snapshot ... ok
test parity_diode_dc_point ... ok
test parity_divider_op_dc ... ok
test parity_mixed_signal_dc_settle ... ok
test parity_rlc_ac_resonant_peak ... ok
test parity_rc_transient ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

   Compiling piperine-solver v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-solver)
    Finished `test` profile [unoptimized] target(s) in 0.77s
     Running tests/parity_baseline.rs (/var/tmp/piperine-target-main/debug/build/piperine-solver/13ffaf08b56d1f87/out/parity_baseline-13ffaf08b56d1f87)
```

`Run paritygrid` - exit 0

```
running 3 tests
SKIP tran_rc: ngspice comparison disabled by PIPERINE_NGSPICE=skip
tran_rc grid on interp: 100 rows matched
tran_rc grid on rust: 100 rows matched
test grid::the_grid_of_tran_rc_has_a_row_at_every_time_ngspice_exports ... ok
test grid::a_skipped_reference_still_runs_the_twin ... ok
tran_rc on interp: 100 pairs, largest |v(out)| deviation from ngspice 8.60249613218178e-5 V
tran_rc on rust: 100 pairs, largest |v(out)| deviation from ngspice 8.60249613218178e-5 V
test grid::tran_rc_on_the_grid_agrees_with_ngspice ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 3.89s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/parity/main.rs (/var/tmp/piperine-target-main/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run commands` - exit 0

```
test commands::test_prints_fail_and_the_failing_records ... ok
test commands::test_prints_fail_fatal_with_the_message ... ok
test commands::test_prints_fail_with_the_fatal_message ... ok
test commands::test_prints_no_table_and_no_other_record ... ok
test commands::test_prints_pass_with_the_check_count ... ok
test commands::test_prints_target_margins_after_the_run_line ... ok
test commands::the_last_line_counts_and_the_exit_code_follows ... ok
test commands::test_runs_every_run_or_the_named_ones ... ok
test commands::verbose_prints_a_source_path_that_exists ... ok

test result: ok. 43 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 20.03s

   Compiling piperine-cli v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-cli)
    Finished `test` profile [unoptimized] target(s) in 1.24s
     Running tests/commands/main.rs (/var/tmp/piperine-target-main/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run options` - exit 0

```
test options::a_relative_output_path_is_under_the_project ... ok
test options::an_unwritable_csv_names_the_path_and_exits_1 ... ok
test options::an_unwritable_plot_names_the_path_and_exits_1 ... ok
test options::csv_and_records_leave_the_header_and_the_wrote_line ... ok
test options::plot_writes_an_svg_and_prints_wrote ... ok
test options::csv_writes_the_table_and_prints_wrote ... ok
test options::records_go_to_the_file_as_json_lines_and_not_to_stdout ... ok
test options::simparam_flag_is_repeatable_and_a_non_number_is_p0010 ... ok
test options::the_divider_with_second_resistance_at_one_kiloohm_gives_5 ... ok
test options::the_stream_flag_keeps_only_that_stream ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 99 filtered out; finished in 9.16s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/commands/main.rs (/var/tmp/piperine-target-main/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run clibook` - exit 0

```
test the_chapter_shows_the_rc_project_file_for_file ... ok
test the_chapter_shows_the_session_options ... ok
test the_chapter_stands_alone ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test the_welcome_chapter_shows_the_rc_project_file_for_file ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 34.26s

   Compiling piperine-cli v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-cli)
    Finished `test` profile [unoptimized] target(s) in 0.47s
     Running tests/book.rs (/var/tmp/piperine-target-main/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run clibook_book_buck` - exit 0

```
running 1 test
test the_buck_block_is_what_the_binary_prints ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.52s

   Compiling piperine-cli v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-cli)
    Finished `test` profile [unoptimized] target(s) in 0.17s
     Running tests/book_buck.rs (/var/tmp/piperine-target-main/debug/build/piperine-cli/b263a1929a0551ee/out/book_buck-b263a1929a0551ee)
```

`Run suite` - exit 0

```
test suite_hygiene::the_on_demand_targets_are_the_buck_set ... ok
test suite_hygiene::the_removed_form_walk_fails_on_a_planted_line ... ok
test suite_hygiene::the_root_manifest_names_its_test_targets ... ok
test suite_hygiene::the_walk_covers_the_three_solver_crates ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok
test suite_report::the_suite_report_has_before_and_after ... ok
test target_plan::no_crate_has_more_targets_than_its_plan ... ok
test test_code::no_allow_in_test_code ... ok
test test_code::no_test_support_is_shared_by_path ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.06s

   Compiling piperine-repository-guards v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-repository-guards)
    Finished `test` profile [unoptimized] target(s) in 0.30s
     Running tests/suite/main.rs (/var/tmp/piperine-target-main/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run analyses` - exit 0

```
test analyses::sensitivity_of_a_discrete_net_is_refused ... ok
test analyses::sensitivity_with_respect_to_a_derived_param_is_refused ... ok
test analyses::sensitivity_with_respect_to_naming_nothing_is_e0801 ... ok
test analyses::tf_output_naming_nothing_is_e0801 ... ok
test analyses::tf_input_must_be_a_voltage_source ... ok
test analyses::the_divider_mid_is_7_5_on_both_backends ... ok
test analyses::the_diode_sweep_has_37_rows ... ok
test analyses::the_rc_corner_is_minus_3_db_and_minus_45_degrees ... ok
test analyses::the_rc_step_follows_one_minus_exp_on_both_backends ... ok

test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 14.08s

   Compiling piperine-api v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-api)
    Finished `test` profile [unoptimized] target(s) in 0.63s
     Running tests/analyses/main.rs (/var/tmp/piperine-target-main/debug/build/piperine-api/32ac21a814f871cd/out/analyses-32ac21a814f871cd)
```

`Run probes` - exit 0

```
running 8 tests
test probes::a_merged_node_is_printed_as_the_node_that_survives ... ok
test probes::a_column_is_named_by_the_full_path ... ok
test probes::a_node_a_net_and_a_flow_resolve_relative_or_full ... ok
test probes::a_node_a_flow_and_a_net_resolve_to_their_columns ... ok
test probes::a_signal_printed_twice_is_two_columns ... ok
test probes::a_probe_with_no_value_in_the_circuit_is_a_failure_naming_it ... ok
test probes::an_entry_that_names_nothing_is_e0801_before_any_analysis ... ok
test probes::the_default_is_the_tops_own_signals_in_order ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 3.01s

   Compiling piperine-api v0.4.0 (/home/keslarek/Git/piperine/crates/piperine-api)
    Finished `test` profile [unoptimized] target(s) in 0.86s
     Running tests/session/main.rs (/var/tmp/piperine-target-main/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```
