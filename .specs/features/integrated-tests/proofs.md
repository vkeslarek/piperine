# integrated-tests proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 76 pass, 4 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run hygiene / test the_on_demand_targets_are_the_buck_set ... ok` | pass |
| C2 | `out=$(cargo test --no-run 2>&1) && echo "$out" / grep -q 'tests/integrated/main.rs' && ! echo "$out" / grep -E` | pass |
| C3 | `run whole / test the_buck_compiles_with_no_warning_and_valid_shapes ... ok` | pass |
| C4 | `git diff --quiet 856d2668 HEAD -- tests/buck_scenarios.rs crates/piperine-parity/tests/buck_whole.rs crates/pi` | **fail** |
| C5 | `run hygiene / test on_demand_targets_are_registered ... ok` | pass |
| C6 | `run hygiene / test the_on_demand_registry_names_only_on_demand_targets ... ok` | pass |
| C7 | `run hygiene / test the_buck_readme_names_every_on_demand_target ... ok` | pass |
| C8 | `run hygiene / test the_on_demand_reader_finds_test_false ... ok` | pass |
| C9 | `run integrated / test package::the_package_declares_its_runs_and_checks_clean ... ok` | pass |
| C10 | `run integrated / test package::every_run_compiles_with_no_warning_and_valid_shapes ... ok` | pass |
| C11 | `run integrated / test package::opening_every_run_leaves_only_the_package_sources ... ok` | pass |
| C12 | `run integrated / test package::the_runs_execute_at_once_in_their_own_build_directories ... ok` | pass |
| C13 | `run harness / test scenario::run::tests::a_failed_run_is_kept_as_its_message_and_the_others_still_run ... ok` | pass |
| C14 | `run integrated / test package::every_run_reports_its_wall_time_and_rows ... ok` | pass |
| C15 | `run harness / test scenario::run::tests::a_completed_run_keeps_every_record_in_delivery_order ... ok` | pass |
| C16 | `run integrated / test threshold::the_counters_read_four_rises_and_four_falls ... ok` | pass |
| C17 | `run integrated / test threshold::the_edges_stream_holds_eight_alternating_records ... ok` | pass |
| C18 | `run integrated / test threshold::each_edge_record_is_where_the_capacitor_crosses_its_threshold ... ok` | pass |
| C19 | `run integrated / test threshold::each_edge_falls_in_its_half_period ... ok` | pass |
| C20 | `run integrated / test threshold::the_capacitor_follows_its_closed_form ... ok` | pass |
| C21 | `run integrated / test sample_hold::each_sample_commits_the_code_of_its_held_voltage ... ok` | pass |
| C22 | `run integrated / test sample_hold::the_code_appears_after_conversion_time_with_a_50_nanoseconds_done_strobe ..` | pass |
| C23 | `run integrated / test sample_hold::the_hold_node_stays_put_while_holding ... ok` | pass |
| C24 | `run integrated / test sample_hold::the_hold_node_tracks_the_source ... ok` | pass |
| C25 | `run integrated / test pwm_filter::each_period_holds_its_duty_on_the_high_and_low_sides ... ok` | pass |
| C26 | `run integrated / test pwm_filter::the_dead_time_is_two_clock_periods_on_both_edges ... ok` | pass |
| C27 | `run integrated / test pwm_filter::the_sides_never_overlap_and_every_never_check_passes ... ok` | pass |
| C28 | `run integrated / test pwm_filter::the_driven_duty_is_latched_at_the_next_wrap ... ok` | pass |
| C29 | `run integrated / test pwm_filter::the_filter_follows_its_closed_form ... ok` | pass |
| C30 | `run integrated / test state_machine::the_phase_follows_the_reference_at_every_edge ... ok` | pass |
| C31 | `run integrated / test state_machine::the_enums_print_as_their_variant_indices ... ok` | pass |
| C32 | `run integrated / test state_machine::the_capacitor_follows_its_closed_form_through_each_phase ... ok` | pass |
| C33 | `run integrated / test state_machine::the_trip_record_is_where_the_capacitor_crosses_0_91_volts ... ok` | pass |
| C34 | `run integrated / test state_machine::two_edges_with_over_voltage_enter_fault_with_the_dump_switch_on ... ok` | pass |
| C35 | `run integrated / test state_machine::the_hiccup_lasts_30_clock_periods_then_retries ... ok` | pass |
| C36 | `run integrated / test state_machine::a_clean_retry_clears_the_fault_and_resumes_the_cycle ... ok` | pass |
| C37 | `run integrated / test state_machine::one_phase_record_per_change_at_its_edge ... ok` | pass |
| C38 | `run integrated / test pi_loop::every_duty_follows_the_pi_reference ... ok` | pass |
| C39 | `run integrated / test pi_loop::the_code_stays_within_three_of_128_after_50_microseconds ... ok` | pass |
| C40 | `run integrated / test pi_loop::every_regulated_check_passes_after_50_microseconds ... ok` | pass |
| C41 | `run integrated / test pi_loop::one_loop_record_per_sample ... ok` | pass |
| C42 | `run integrated / test pi_loop::the_table_has_10001_rows_on_the_10_nanoseconds_grid ... ok` | pass |
| C43 | `run integrated / test pi_loop::the_duty_saturates_and_the_integrator_holds ... ok` | pass |
| C44 | `run sourcehost / test a_host_square_into_the_rc_matches_tran_square_rc ... ok` | pass |
| C45 | `grep -q "tran 0.1u 42u 0 10n uic" tests/e2e/twins/tran_square_rc.cir` | pass |
| C46 | `git diff --diff-filter=MD --quiet 856d2668 HEAD -- crates/piperine-parity/src/contract.rs crates/piperine-tran` | **fail** |
| C47 | `run cliintegrated / test pi_loop_prints_its_run_line_and_10001_rows_ending_near_128 ... ok` | pass |
| C48 | `run cliintegrated / test pi_loop_prints_no_failed_check_and_records_every_passing_one ... ok` | pass |
| C49 | `run cliintegrated / test piperine_test_passes_pi_loop_and_threshold ... ok` | pass |
| C50 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C51 | `run clibookbuck / test the_buck_block_is_what_the_binary_prints ... ok` | **fail** |
| C52 | `run clibook / test the_buck_block_shows_the_example_files ... ok` | pass |
| C53 | `run bookbuck / test the_buck_bench_starts_with_the_supervisor_off ... ok` | pass |
| C54 | `run bookcli / test the_buck_bench_of_the_chapter_is_the_example ... ok` | pass |
| C55 | `run bookguards / test every_block_of_the_book_has_one_row ... ok` | pass |
| C56 | `run bookguards / test binary_claims_name_command_line_tests ... ok` | pass |
| C57 | `run sources / test two_commits_exchange_two_carriers ... ok` | pass |
| C58 | `run sources / test never_reports_each_rising_edge ... ok` | pass |
| C59 | `run sources / test time::every_from_the_standard_library_fires_once_per_period ... ok` | pass |
| C60 | `! test -e crates/piperine-parity/tests/buck_commits.rs && ! test -e crates/piperine-parity/tests/buck_records.` | pass |
| C61 | `test -f crates/piperine-parity/tests/digital/time.msl && ! grep -rq "buck::" crates/piperine-parity/tests/digi` | pass |
| C62 | `run hygiene_repository_records / test repository_records::the_buck_readme_says_when_to_run_the_buck_on_demand ` | pass |
| C63 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C64 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C66 | `run shape / test root_tests_hold_no_end_to_end_target ... ok` | pass |
| C65 | `grep -q "^### MD-77" .specs/STATE.md && grep -q "unknown-semantics-per-level" .specs/STATE.md` | pass |
| C67 | `run integrated / test half_bridge::the_nested_instance_paths_print_and_the_driver_sees_the_command ... ok` | pass |
| C68 | `run integrated / test half_bridge::each_gate_follows_its_command_by_the_driver_delay ... ok` | pass |
| C69 | `run integrated / test half_bridge::the_interlock_holds_on_every_clock_edge_and_on_every_row ... ok` | pass |
| C70 | `run integrated / test half_bridge::the_shunt_follows_its_closed_form_through_the_ramp ... ok` | pass |
| C71 | `run integrated / test half_bridge::the_supply_ramp_is_five_steps_ending_at_one_volt ... ok` | pass |
| C72 | `run integrated / test half_bridge::the_low_phase_decays_with_the_load_time_constant ... ok` | pass |
| Run clibookbuck | `cargo test -p piperine-cli --test book_buck` | **fail** - exit 101 |
| Build | `cargo build -p piperine -p piperine-parity -p piperine-api -p piperine-cli -p piperine-language -p piperine-so` | pass |
| Build | `cargo test --no-run -p piperine --test buck_scenarios 2>&1 / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test --no-run -p piperine-parity --test buck_whole --test buck_dpwm --test buck_control --test buck_boun` | pass |
| Build | `cargo test --no-run -p piperine-api --test buck_long 2>&1 / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test --no-run -p piperine-cli --test buck 2>&1 / (! grep -qE '^(warning/error)')` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries workspace_shape::` | pass |

## Output

`Run hygiene` - exit 0

```
test suite_hygiene::the_walk_covers_the_three_solver_crates ... ok
test suite_hygiene::root_targets_match_the_naming_rule ... ok
test suite_hygiene::every_integration_target_declares_its_scope ... ok
test suite_hygiene::no_msl_file_uses_a_removed_form ... ok
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::no_disabled_test_code ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; finished in 2.14s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run whole` - exit 0

```
running 3 tests
test the_buck_compiles_with_no_warning_and_valid_shapes ... ok
test a_buck_that_is_not_enabled_stays_off_with_vin_ok_high ... ok
test no_never_record_fails_while_not_enabled ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.83s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/buck_whole.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/eb1c7c6da86df6b6/out/buck_whole-eb1c7c6da86df6b6)
```

`Run integrated` - exit 0

```
test threshold::the_counters_read_four_rises_and_four_falls ... ok
test threshold::the_edges_stream_holds_eight_alternating_records ... ok
test threshold::the_capacitor_follows_its_closed_form ... ok
test sample_hold::the_hold_node_stays_put_while_holding ... ok
test suite::a_failed_run_panics_every_asker_with_its_message_and_an_unknown_run_is_named ... ok
test sample_hold::the_hold_node_tracks_the_source ... ok
test pwm_filter::the_filter_follows_its_closed_form ... ok
test sample_hold::the_done_strobe_is_exactly_50_nanoseconds_wide ... ok
test package::opening_every_run_leaves_only_the_package_sources ... ok
test package::every_run_compiles_with_no_warning_and_valid_shapes ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 22.35s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/integrated/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/705a1982bd4c7584/out/integrated-705a1982bd4c7584)
```

`Run harness` - exit 0

```
test scenario::trace::tests::first_crossing_is_the_first_row_at_or_past_the_level_after_a_time ... ok
test scenario::trace::tests::largest_rise_is_the_biggest_step_up_and_negative_on_a_decay ... ok
test scenario::trace::tests::peak_to_peak_is_the_largest_minus_the_smallest ... ok
test scenario::trace::tests::mean_is_the_arithmetic_mean_of_the_rows ... ok
test scenario::trace::tests::decay_time_constant_recovers_an_exponential ... ok
test scenario::run::tests::a_completed_run_keeps_every_record_in_delivery_order ... ok
test scenario::stimulus::tests::a_stimulus_is_applied_to_the_session_and_its_drives_and_sets_land ... ok
test scenario::stimulus::tests::a_refused_action_is_returned_naming_it ... ok
test scenario::run::tests::each_run_builds_in_its_own_directory ... ok
test scenario::run::tests::a_failed_run_is_kept_as_its_message_and_the_others_still_run ... ok

test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 26 filtered out; finished in 4.90s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/31627c12650abb92/out/piperine_parity-31627c12650abb92)
```

`Run sourcehost` - exit 0

```
running 4 tests
test host::a_host_driven_rc_step_matches_tran_rc ... ok
test host::a_host_pwl_into_the_rc_matches_tran_pwl_rc ... ok
test host::a_host_driven_rc_matches_ac_rc_in_ac ... ok
test host::a_host_square_into_the_rc_matches_tran_square_rc ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 3.14s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/source_host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/248f8134464b66e2/out/source_host-248f8134464b66e2)
```

`Run cliintegrated` - exit 0

```
running 3 tests
test integrated::pi_loop_prints_its_run_line_and_10001_rows_ending_near_128 ... ok
test integrated::piperine_test_passes_pi_loop_and_threshold ... ok
test integrated::pi_loop_prints_no_failed_check_and_records_every_passing_one ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 103 filtered out; finished in 6.51s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test the_chapter_shows_the_session_options ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test the_cycle_counter_prints_three_pulses ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 36.02s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run clibookbuck` - exit 101

```
5.985000e-4  128                         Regulate      8.034380e-1
5.990000e-4  128                         Regulate      8.033096e-1
5.995000e-4  128                         Regulate      8.029870e-1
6.000000e-4  128                         Regulate      8.024729e-1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    the_buck_block_is_what_the_binary_prints

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.73s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book_buck.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b263a1929a0551ee/out/book_buck-b263a1929a0551ee)
error: test failed, to rerun pass `-p piperine-cli --test book_buck`
```

`Run bookbuck` - exit 0

```
running 1 test
test the_buck_bench_starts_with_the_supervisor_off ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.21s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/buck.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/bda701e890673ae1/out/book_buck-bda701e890673ae1)
```

`Run bookcli` - exit 0

```
test cli::each_mistake_of_the_run_table_is_p0010 ... ok
test cli::the_options_carry_the_names_ngspice_gives_its_options_in_lowercase ... ok
test cli::tf_names_its_source_by_instance_or_in_full_and_refuses_what_is_no_voltage_source ... ok
test cli::from_trims_the_table_and_leaves_the_solver_and_the_records_alone ... ok
test cli::the_records_of_one_instant_come_in_the_order_the_solver_delivers_them ... ok
test cli::a_node_gives_its_voltage_a_digital_signal_its_value_and_an_instance_its_current ... ok
test cli::a_nodeset_seeds_the_operating_point_of_ac_and_transient ... ok
test cli::the_square_wave_rc_closes_its_orbit_over_one_period ... ok
test cli::the_rc_project_of_the_chapter_runs_its_operating_point_and_its_step_response ... ok
test cli::the_bounds_of_the_solver_have_the_defaults_and_the_keys_the_chapter_gives ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 339 filtered out; finished in 11.81s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookguards` - exit 0

```
test welcome::the_rc_step_charges_as_the_book_says ... ok
test welcome::the_rc_project_holds_its_operating_point_and_its_netlist ... ok
test welcome::a_monitor_that_checks_every_edge_writes_one_record_per_edge ... ok
test values::an_undriven_top_level_in_port_with_no_default_is_refused ... ok
test welcome::si_suffixes_are_f64_and_a_plain_number_is_an_integer ... ok
test welcome::the_inverter_drives_its_output_a_propagation_delay_after_its_input ... ok
test welcome::the_delayed_bench_steps_at_one_microsecond ... ok
test welcome::adding_or_removing_an_emit_gives_the_same_waveforms ... ok
test values::the_monitor_file_runs_its_window_monitor_its_adder_and_its_logic_peek ... ok
test welcome::the_status_paragraph_lists_what_is_still_refused_and_one_item_runs ... ok

test result: ok. 358 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 97.56s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run sources` - exit 0

```
test events::settle_records_follow_every_microstep_of_their_time_point ... ok
test events::a_time_point_with_no_settle_reaction_adds_no_microstep_and_no_record ... ok
test events::settle_runs_once_per_time_point_across_a_jump ... ok
test records::never_reports_each_rising_edge ... ok
test records::records_of_two_reactions_are_told_apart ... ok
test events::settle_runs_at_the_operating_point_each_dc_point_and_the_last_instant ... ok
test time::every_from_the_standard_library_fires_once_per_period ... ok
test time::a_reaction_reads_now_and_static_from_source ... ok
test time::rise_and_fall_fire_on_transitions ... ok
test records::records_of_two_reactions_at_different_statements_keep_their_texts ... ok

test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 33.67s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_execution/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/81febdf344ae1639/out/source_execution-81febdf344ae1639)
```

`Run hygiene_repository_records` - exit 0

```
running 6 tests
test repository_records::the_buck_readme_says_how_to_run_it ... ok
test repository_records::the_buck_readme_says_when_to_run_the_buck_on_demand ... ok
test repository_records::gaps_section_10_lists_exactly_the_owned_codes ... ok
test repository_records::the_roadmap_is_forward_looking ... ok
test repository_records::the_generics_check_ids_are_unique_across_its_phases ... ok
test repository_records::the_generics_checks_file_holds_every_phase ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.01s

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

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.24s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run shape` - exit 0

```
running 8 tests
test workspace_shape::a_declared_main_target_accounts_for_its_own_modules_only ... ok
test workspace_shape::default_members_are_the_green_crates ... ok
test workspace_shape::instructions_list_the_kept_crates ... ok
test workspace_shape::examples_hold_only_package_sources ... ok
test workspace_shape::the_root_package_is_a_reexport_and_nothing_else ... ok
test workspace_shape::solver_manifest_has_no_in_tree_development_dependency ... ok
test workspace_shape::state_records_the_solver_structure_decision ... ok
test workspace_shape::root_tests_hold_no_end_to_end_target ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 12 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/boundaries/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/9a7ea3ddb4a8410a/out/boundaries-9a7ea3ddb4a8410a)
```

`out=$(cargo test --no-run 2>&1) && echo "$out" / grep -q 'tests/integrated/main.rs' && ! echo "$out" / grep -E` - exit 0

```
(no output)
```

`git diff --quiet 856d2668 HEAD -- tests/buck_scenarios.rs crates/piperine-parity/tests/buck_whole.rs crates/pi` - exit 1

```
(no output)
```

`grep -q "tran 0.1u 42u 0 10n uic" tests/e2e/twins/tran_square_rc.cir` - exit 0

```
(no output)
```

`git diff --diff-filter=MD --quiet 856d2668 HEAD -- crates/piperine-parity/src/contract.rs crates/piperine-tran` - exit 1

```
(no output)
```

`! test -e crates/piperine-parity/tests/buck_commits.rs && ! test -e crates/piperine-parity/tests/buck_records.` - exit 0

```
(no output)
```

`test -f crates/piperine-parity/tests/digital/time.msl && ! grep -rq "buck::" crates/piperine-parity/tests/digi` - exit 0

```
(no output)
```

`grep -q "^### MD-77" .specs/STATE.md && grep -q "unknown-semantics-per-level" .specs/STATE.md` - exit 0

```
(no output)
```
