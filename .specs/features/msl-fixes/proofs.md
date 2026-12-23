# msl-fixes proofs

**HEAD**: 6bbaa4470
**Tree**: clean
**Shell**: /bin/sh
**Result**: 90 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run sfix / test finish_ends_the_transient_at_its_instant ... ok` | pass |
| C2 | `run sfix / test fatal_ends_the_transient_at_its_instant ... ok` | pass |
| C3 | `run sfix / test fixes::a_run_that_never_calls_finish_runs_to_stop ... ok` | pass |
| C4 | `run sfix / test finish_ends_an_operating_point ... ok` | pass |
| C5 | `run records / test a_run_ended_by_finish_gives_its_rows_to_the_instant ... ok` | pass |
| C6 | `run clirun / test run_prints_the_fatal_line_and_exits_1 ... ok` | pass |
| C7 | `run clicmd / test test_prints_fail_with_the_fatal_message ... ok` | pass |
| C8 | `run clicmd / test test_passes_a_run_ended_by_finish ... ok` | pass |
| C9 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C10 | `run tmod / test a_where_that_reads_a_later_param_is_e0318 ... ok` | pass |
| C11 | `run tmod / test a_where_over_its_own_and_earlier_params_is_accepted ... ok` | pass |
| C12 | `run sfix / test a_literal_flow_source_builds_and_runs ... ok` | pass |
| C13 | `run sfix / test a_literal_potential_source_builds_and_runs ... ok` | pass |
| C14 | `run sfix / test a_carrier_driven_current_builds_and_runs ... ok` | pass |
| C15 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C16 | `run sfix / test a_cross_over_a_maybe_unknown_carrier_builds ... ok` | pass |
| C17 | `run sfix / test absdelta_fires_every_two_tenths_of_a_volt ... ok` | pass |
| C18 | `run watch / test a_nan_cross_watch_is_unknown_and_never_fires ... ok` | pass |
| C19 | `run watch / test an_infinite_cross_watch_fails_the_solve ... ok` | pass |
| C20 | `run sfix / test left_out_optional_arguments_are_none ... ok` | pass |
| C21 | `run sfix / test a_named_optional_argument_binds_by_name ... ok` | pass |
| C22 | `run sfix / test a_plain_value_for_an_option_is_some ... ok` | pass |
| C23 | `run sfix / test none_and_some_pass_positionally ... ok` | pass |
| C24 | `run tvalues / test a_named_argument_that_is_not_optional_or_bound_is_e0140 ... ok` | pass |
| C25 | `run tvalues / test a_wrong_argument_count_is_e0141 ... ok` | pass |
| C26 | `run tvalues / test an_option_before_a_required_parameter_is_positional_only ... ok` | pass |
| C27 | `run sfix / test an_enum_deriving_partial_ord_orders_its_variants_in_a_reaction ... ok` | pass |
| C28 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C29 | `run sfix / test two_analog_blocks_act_as_one ... ok` | pass |
| C30 | `run eanalog / test two_analog_blocks_keep_their_locals_apart ... ok` | pass |
| C31 | `run senv / test bound_step_caps_every_step ... ok` | pass |
| C32 | `run senv / test the_smaller_of_two_caps_wins ... ok` | pass |
| C33 | `run senv / test a_non_positive_bound_step_is_e0509 ... ok` | pass |
| C34 | `run eanalog / test bound_step_under_an_if_is_p0001 ... ok` | pass |
| C35 | `run senv / test environment::frequency_follows_the_ac_sweep ... ok` | pass |
| C36 | `run senv / test environment::frequency_is_zero_outside_a_sweep ... ok` | pass |
| C37 | `run senv / test environment::frequency_in_a_reaction_is_zero ... ok` | pass |
| C38 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C39 | `run senv / test analysis_dc_holds_in_an_op ... ok` | pass |
| C40 | `run senv / test analysis_transient_holds_in_a_transient ... ok` | pass |
| C41 | `run senv / test analysis_ac_holds_in_an_ac_run ... ok` | pass |
| C42 | `run env / test a_noise_operating_point_carries_the_noise_flag ... ok` | pass |
| C43 | `run senv / test a_reaction_reads_the_analysis_kind ... ok` | pass |
| C44 | `run sfix / test cross_with_tolerances_runs ... ok` | pass |
| C45 | `run plan / test bound_step_is_a_cap_watch_and_cross_tolerances_are_pins ... ok` | pass |
| C46 | `run sfix / test a_cross_with_ttol_fires_within_it ... ok` | pass |
| C47 | `run edig / test a_cross_tolerance_that_is_not_constant_is_p0001 ... ok` | pass |
| C48 | `run sfix / test above_with_an_emit_writes_one_record_at_its_crossing ... ok` | pass |
| C49 | `run sfix / test above_true_from_the_start_writes_one_record_at_zero ... ok` | pass |
| C50 | `run sfix / test two_disjuncts_of_one_microstep_run_the_body_once ... ok` | pass |
| C51 | `run frozen / test the_interpreter_refuses_each_new_form_by_name ... ok` | pass |
| C52 | `run tvalues / test values::every_value_method_row_types_with_its_signature ... ok` | pass |
| C53 | `run scat / test f64_rows_equal_rusts_bit_for_bit_in_analog_and_in_a_reaction ... ok` | pass |
| C54 | `run tlib / test runtime::real::tests::the_differentiable_rows_agree_with_finite_differences ... ok` | pass |
| C55 | `run tlib / test runtime::real::tests::the_piecewise_rows_have_derivative_zero_or_one ... ok` | pass |
| C56 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C57 | `run tvalues / test values::a_method_outside_value_method_on_f64_is_e0161 ... ok` | pass |
| C58 | `run tint / test integers::every_integer_method_row_types_with_its_signature ... ok` | pass |
| C59 | `run scat / test pow_wraps ... ok` | pass |
| C60 | `run scat / test saturating_rows_clamp ... ok` | pass |
| C61 | `run scat / test checked_rows_give_none_on_overflow ... ok` | pass |
| C62 | `run scat / test rem_euclid_by_zero_faults_naming_it ... ok` | pass |
| C63 | `run scat / test signed_abs_signum_rem_euclid_follow_rust ... ok` | pass |
| C64 | `run tint / test abs_and_signum_on_an_unsigned_integer_are_e0161 ... ok` | pass |
| C65 | `run scat / test unwrap_and_expect_of_some_give_the_payload ... ok` | pass |
| C66 | `run scat / test unwrap_of_none_faults_naming_unwrap ... ok` | pass |
| C67 | `run scat / test expect_of_none_faults_with_its_message ... ok` | pass |
| C68 | `run scat / test unwrap_or_else_evaluates_its_default_for_none_only ... ok` | pass |
| C69 | `run scat / test map_and_and_then_bind_the_payload ... ok` | pass |
| C70 | `run scat / test or_takes_the_first_some ... ok` | pass |
| C71 | `run scat / test then_and_then_some_follow_the_bool ... ok` | pass |
| C72 | `run evalues / test values::a_str_the_run_chooses_is_read_by_panic_expect_and_a_comparison ... ok` | pass |
| C73 | `run tcomp / test compound::a_method_missing_from_bool_and_option_is_e0161 ... ok` | pass |
| C74 | `run scat / test db10_and_db20_run ... ok` | pass |
| C75 | `run scat / test catalogue::db10_and_db20_type_check_from_the_standard_library ... ok` | pass |
| C76 | `run clibook / test the_cycle_counter_prints_three_pulses ... ok` | pass |
| C77 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C78 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C79 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C80 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C81 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok` | pass |
| C82 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C83 | `run sfix / test a_cross_over_a_nan_of_known_values_fails_the_solve ... ok` | pass |
| C84 | `run scat / test a_crossed_or_nan_clamp_in_analog_faults_naming_it ... ok` | pass |
| C85 | `run sfix / test the_ttol_given_to_a_cross_reaches_the_solver ... ok` | pass |
| C86 | `run sfix / test a_cross_ttol_that_is_not_positive_is_e0510 ... ok` | pass |
| C87 | `run sfix / test a_zero_argument_function_builds_and_runs ... ok` | pass |
| Build | `cargo build -p piperine-language -p piperine-ir -p piperine-plan -p piperine-transpile -p piperine-interpreter` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries` | pass |

## Output

`Run sfix` - exit 0

```
test fixes::two_analog_blocks_act_as_one ... ok
test fixes::fatal_ends_the_transient_at_its_instant ... ok
test fixes::an_enum_deriving_partial_ord_orders_its_variants_in_a_reaction ... ok
test fixes::cross_with_tolerances_runs ... ok
test fixes::two_disjuncts_of_one_microstep_run_the_body_once ... ok
test fixes::none_and_some_pass_positionally ... ok
test fixes::finish_ends_the_transient_at_its_instant ... ok
test fixes::finish_ends_an_operating_point ... ok
test fixes::left_out_optional_arguments_are_none ... ok
test fixes::the_ttol_given_to_a_cross_reaches_the_solver ... ok

test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 90 filtered out; finished in 18.76s

    Finished `test` profile [unoptimized] target(s) in 0.43s
     Running tests/source_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/ba73699157965daf/out/source_values-ba73699157965daf)
```

`Run records` - exit 0

```
test records::a_text_field_is_the_sources_literal ... ok
test records::a_run_ended_by_finish_gives_its_rows_to_the_instant ... ok
test records::a_reserved_stream_keeps_its_name_and_its_site ... ok
test records::a_stream_named_like_a_signal_of_the_same_record_size_keeps_the_signals_changes ... ok
test records::an_emit_gives_one_record_with_time_instance_stream_and_fields ... ok
test records::a_require_is_a_pass_or_a_fail ... ok
test records::a_record_holds_its_declared_fields_only ... ok
test records::a_fatal_record_ends_the_run ... ok
test records::records_arrive_in_time_order ... ok
test records::keep_matches_a_stream_name_or_its_full_path ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 13.89s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/records/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/63d2c8e8c034f3fa/out/records-63d2c8e8c034f3fa)
```

`Run clirun` - exit 0

```
test run::an_array_of_carriers_prints_by_element_and_whole_in_every_format ... ok
test run::a_fatal_run_prints_its_message_and_exits_1 ... ok
test run::composites_print_in_each_output_format ... ok
test run::the_project_flag_uses_that_directory_and_never_searches ... ok
test run::run_of_a_top_with_a_node_port_is_e0810 ... ok
test run::records_stay_when_the_analysis_fails ... ok
test run::number_widths_print_exactly_in_every_format ... ok
test run::run_prints_the_fatal_line_and_exits_1 ... ok
test run::param_of_an_integer_from_the_command_line_reads_from_the_start ... ok
test run::stdout_is_the_same_from_two_caches_and_two_directories ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 19.35s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run clicmd` - exit 0

```
test commands::test_prints_no_table_and_no_other_record ... ok
test commands::a_new_project_checks_runs_and_tests ... ok
test commands::test_prints_pass_with_the_check_count ... ok
test commands::a_second_build_is_cached_and_compiles_nothing ... ok
test commands::build_prints_one_line_per_run ... ok
test commands::test_prints_fail_and_the_failing_records ... ok
test commands::the_last_line_counts_and_the_exit_code_follows ... ok
test commands::test_runs_every_run_or_the_named_ones ... ok
test commands::verbose_prints_a_source_path_that_exists ... ok
test commands::clean_cache_removes_the_compiled_cache ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 64 filtered out; finished in 17.72s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.33s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run tmod` - exit 0

```
test modules::a_where_that_reads_a_later_param_is_e0318 ... ok
test modules::a_placement_checks_nodes_count_and_params ... ok
test modules::a_where_on_a_module_or_fn_is_bool ... ok
test modules::a_named_connection_that_is_no_trailing_option_input_is_e0140 ... ok
test modules::an_expression_on_a_carrier_port_that_is_not_in_is_e0315 ... ok
test modules::a_core_primitive_is_checked_where_it_is_written ... ok
test modules::a_trailing_option_value_input_passed_by_name_binds_it ... ok
test modules::params_are_f64_or_bool ... ok
test modules::an_environment_function_in_a_const_context_is_e0323 ... ok
test modules::ports_and_signals_are_nodes_and_gnd_fits_any ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 51 filtered out; finished in 1.10s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run watch` - exit 0

```
test assembly_watch::accept_reports_the_smallest_cap ... ok
test assembly_watch::a_cross_watch_fires_on_a_rising_sign_change ... ok
test assembly_watch::accept_fails_with_e0509_on_an_invalid_cap ... ok
test assembly_watch::a_cap_of_minus_infinity_or_nan_is_e0509 ... ok
test assembly_watch::a_trace_record_survives_a_rejected_step ... ok
test assembly_watch::an_instance_lists_its_terms_and_var_watches_and_reads_a_term ... ok
test assembly_watch::an_infinite_cross_watch_fails_the_solve ... ok
test assembly_watch::rising_reports_a_sign_change_without_accepting ... ok
test assembly_watch::a_nan_cross_watch_is_unknown_and_never_fires ... ok
test assembly_watch::a_var_watch_is_readable_at_an_accepted_solution ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 35 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/assembly/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/231e2a4c72d92ef4/out/assembly-231e2a4c72d92ef4)
```

`Run tvalues` - exit 0

```
test values::an_option_before_a_required_parameter_is_positional_only ... ok
test values::catalogue_methods_on_f64_are_f64 ... ok
test values::diagnostics_come_in_source_order_one_per_expression ... ok
test values::literals_are_f64_or_bool ... ok
test values::comparing_an_enum_without_partial_ord_is_e0180 ... ok
test values::operators_type_as_rust_types_them ... ok
test values::the_std_pnjlim_checks_clean ... ok
test values::include_str_in_a_const_is_a_str ... ok
test values::a_named_emitting_fn_where_emit_is_not_allowed_is_e0601 ... ok
test values::include_str_outside_a_const_is_e0610 ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 57 filtered out; finished in 2.34s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/types_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/e54f3167f144e5d2/out/types_values-e54f3167f144e5d2)
```

`Run eanalog` - exit 0

```
test analog::sites_are_numbered_in_source_order_and_named ... ok
test analog::potential_and_flow_on_one_branch_is_e0415 ... ok
test analog::frequency_analysis_and_bound_step_lower ... ok
test analog::two_analog_blocks_keep_their_locals_apart ... ok
test analog::the_device_bodies_equal_the_structural_goldens ... ok
test analog::a_branch_from_a_node_to_itself_is_e0241 ... ok
test analog::value_code_lowers_to_the_same_forms_and_functions_once ... ok
test analog::bound_step_under_an_if_is_p0001 ... ok
test analog::a_quantity_attribute_outside_the_three_is_e0204 ... ok
test analog::a_ddt_off_the_top_of_a_flow_contribution_is_refused ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 30 filtered out; finished in 1.96s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/elab_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2bc09a24bfc47a27/out/elab_analog-2bc09a24bfc47a27)
```

`Run senv` - exit 0

```
test environment::analysis_dc_holds_in_an_op ... ok
test environment::analysis_ac_holds_in_an_ac_run ... ok
test environment::frequency_follows_the_ac_sweep ... ok
test environment::analysis_transient_holds_in_a_transient ... ok
test environment::the_smaller_of_two_caps_wins ... ok
test environment::a_reaction_reads_the_analysis_kind ... ok
test environment::frequency_is_zero_outside_a_sweep ... ok
test environment::frequency_in_a_reaction_is_zero ... ok
test environment::bound_step_caps_every_step ... ok
test environment::a_non_positive_bound_step_is_e0509 ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 59 filtered out; finished in 11.74s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/source_behavior/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/0647a2a853560f50/out/source_behavior-0647a2a853560f50)
```

`Run env` - exit 0

```
running 6 tests
test environment::a_noise_operating_point_carries_the_noise_flag ... ok
test environment::an_ac_operating_point_carries_the_ac_flag ... ok
test environment::a_transient_operating_point_carries_the_tran_flag ... ok
test environment::a_discrete_function_reads_gmin_and_source_scale ... ok
test environment::analog_and_reactions_read_one_gmin_at_the_transient_start ... ok
test environment::a_reaction_reads_temperature_gmin_and_source_scale ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 108 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run plan` - exit 0

```
running 8 tests
test amended_shape::frequency_reads_the_ambient_and_analysis_reads_its_global_pin ... ok
test amended_shape::a_previous_value_is_the_previous_part_of_the_pin ... ok
test amended_shape::a_stream_is_a_record_pin_with_one_field_per_value ... ok
test amended_shape::a_fired_read_names_the_event_pin ... ok
test amended_shape::an_at_event_is_a_pin_an_arming_reaction_and_a_replace_statement ... ok
test amended_shape::time_and_static_are_ambient_reads ... ok
test amended_shape::bound_step_is_a_cap_watch_and_cross_tolerances_are_pins ... ok
test amended_shape::a_flow_read_is_the_branch_pin_and_a_potential_ddt_is_a_ddt_term ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 52 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/shape/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/51d8e75802b97161/out/shape-51d8e75802b97161)
```

`Run edig` - exit 0

```
test digital::a_generic_event_function_runs_for_the_nature_it_is_called_at ... ok
test digital::every_signal_carrier_is_a_design_net ... ok
test digital::an_event_function_chooses_between_events_by_a_value_decided_at_the_instant ... ok
test digital::carriers_follow_ports_then_signals ... ok
test digital::an_event_function_binds_its_arguments_as_a_call_does ... ok
test digital::an_event_function_call_lowers_to_its_body_event ... ok
test digital::the_core_goldens_are_unchanged ... ok
test digital::every_ir_passes_check ... ok
test digital::the_design_is_not_written ... ok
test digital::elaborating_twice_gives_the_same_print ... ok

test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 62 filtered out; finished in 12.03s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/elab_digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/69f123a7339089c6/out/elab_digital-69f123a7339089c6)
```

`Run frozen` - exit 0

```
test frozen::a_param_of_another_type_is_refused_naming_the_transpiled_backend ... ok
test frozen::a_table_expression_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_operator_by_name ... ok
test frozen::each_number_width_is_refused_by_name ... ok
test frozen::an_analog_body_without_new_forms_still_runs_on_the_interpreter ... ok
test frozen::each_generics_form_is_refused_by_name ... ok
test frozen::the_level_nodes_are_refused_by_name ... ok
test frozen::each_composite_values_form_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_structure_form_by_name ... ok
test frozen::the_interpreter_refuses_each_new_form_by_name ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run scat` - exit 0

```

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/source_stdlib/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/5d108c490ac032d6/out/source_stdlib-5d108c490ac032d6)

thread '<unnamed>' (3260623) panicked at /var/tmp/piperine-clarity-target/tmp/catalogue/cache/rust/.staging-1e24032f97f416b5a1f1c9f33e97c069-1784239-26/runtime.rs:354:13:
`clamp` with a lower bound 2.0 above the upper bound 1.0, or a NaN bound
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread '<unnamed>' (3260623) panicked at /var/tmp/piperine-clarity-target/tmp/catalogue/cache/rust/.staging-86db943ab4d0268f083ebf0e6978e09a-1784239-37/runtime.rs:354:13:
`clamp` with a lower bound NaN above the upper bound 1.0, or a NaN bound
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread '<unnamed>' (3260623) panicked at /var/tmp/piperine-clarity-target/tmp/catalogue/cache/rust/.staging-78d67ad569b5bb22faf0826b70285e01-1784239-60/runtime.rs:354:13:
`clamp` with a lower bound 0.0 above the upper bound NaN, or a NaN bound
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
```

`Run tlib` - exit 0

```
test toolchain::unpack::tests::a_path_that_climbs_out_is_refused ... ok
test toolchain::fetch::tests::a_missing_source_names_the_url ... ok
test toolchain::fetch::tests::a_file_of_another_hash_is_a_named_error_and_is_removed ... ok
test print::digital::tests::drives_and_events_print_as_discrete_functions ... ok
test toolchain::unpack::tests::components_merge_into_one_directory_without_the_installer ... ok
test runtime::integer::tests::a_shift_by_the_width_or_more_is_the_truncated_result ... ok
test runtime::integer::tests::integer_rows_wrap_saturate_and_test_overflow ... ok
test runtime::real::tests::each_row_has_the_value_of_rusts_method ... ok
test runtime::integer::tests::arithmetic_wraps_at_every_width ... ok
test runtime::control::tests::trips_panic_past_two_to_the_twenty_four ... ok

test result: ok. 62 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/42bcb540dd9e7f82/out/piperine_transpile-42bcb540dd9e7f82)
```

`Run tint` - exit 0

```
test integers::integer_types_and_constants_have_types ... ok
test integers::every_integer_method_row_types_with_its_signature ... ok
test integers::a_shift_takes_any_integer_amount ... ok
test integers::min_max_clamp_and_floor_are_typed ... ok
test integers::mixed_integer_operands_are_p0002 ... ok
test integers::a_literal_out_of_range_is_e0909 ... ok
test integers::a_bare_literal_takes_the_type_its_later_uses_fix ... ok
test integers::every_accepted_call_has_a_callee ... ok
test integers::integer_operators_take_one_type ... ok
test integers::as_goes_between_integers_and_f64 ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 73 filtered out; finished in 2.90s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/types_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/e54f3167f144e5d2/out/types_values-e54f3167f144e5d2)
```

`Run evalues` - exit 0

```
test values::folded_casts_shifts_and_sums_wrap_as_compiled_code_does ... ok
test values::integers_lower_to_typed_ir ... ok
test values::a_const_that_depends_on_itself_is_e0188 ... ok
test values::an_enum_is_its_tag_and_a_match_is_an_if_chain ... ok
test values::option_rows_lower_on_the_pair ... ok
test values::an_option_is_a_flag_and_a_payload ... ok
test values::a_const_reading_a_run_value_is_e0188 ... ok
test values::numeric_rows_lower_to_methods_and_checked_operations_to_pairs ... ok
test values::a_constant_division_by_zero_is_e0104 ... ok
test values::a_row_that_takes_an_fn_runs_a_functions_name_or_a_closure_variable_as_a_closure_literal ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 64 filtered out; finished in 2.92s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run tcomp` - exit 0

```
test compound::if_let_some_binds_the_payload ... ok
test compound::every_option_and_bool_row_types_with_a_closure_or_value ... ok
test compound::a_method_missing_from_bool_and_option_is_e0161 ... ok
test compound::match_is_typed_over_enums_bools_integers_and_options ... ok
test compound::option_values_and_their_methods_are_typed ... ok
test compound::a_nested_pattern_inside_some_covers_its_payload ... ok
test compound::a_match_that_is_not_exhaustive_is_e0180 ... ok
test compound::a_carrier_method_on_a_local_value_is_e0161_like_rise ... ok
test compound::a_tuple_let_names_each_component ... ok
test compound::unit_enums_and_their_variants_are_typed ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 0.95s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/types_patterns/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9aa65b31ba50b6d5/out/types_patterns-9aa65b31ba50b6d5)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test the_chapter_shows_the_session_options ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 50.96s

    Finished `test` profile [unoptimized] target(s) in 0.12s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run twins` - exit 0

```
running 6 tests
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_three_op_twins_run_on_both_backends ... ok
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 30.07s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```
