# host-ii proofs

**HEAD**: 6bbaa4470
**Tree**: clean
**Shell**: /bin/sh
**Result**: 131 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run apilib / test request::tests::option_keys_are_read_for_every_analysis ... ok` | pass |
| C2 | `run clilib / test cli::tests::every_run_key_has_its_flag ... ok` | pass |
| C3 | `run apilib / test request::tests::tolerance_keys_must_be_positive ... ok` | pass |
| C4 | `run apilib / test request::tests::temp_must_be_above_absolute_zero ... ok` | pass |
| C5 | `run apilib / test request::tests::bounds_must_be_whole_numbers_of_at_least_one ... ok` | pass |
| C6 | `run apioptions / test a_nodeset_naming_nothing_is_e0801 ... ok` | pass |
| C7 | `run apioptions / test no_option_gives_the_default_context ... ok` | pass |
| C8 | `run apioptions / test tolerance_keys_reach_the_context ... ok` | pass |
| C9 | `run apioptions / test temp_is_celsius_read_by_temperature ... ok` | pass |
| C10 | `run apioptions / test a_nodeset_seeds_the_operating_point_and_keeps_its_solution ... ok` | pass |
| C11 | `run apioptions / test resolution_rounds_an_at_to_its_tick ... ok` | pass |
| C12 | `run apioptions / test maxrounds_bounds_the_operating_point ... ok` | pass |
| C13 | `run apioptions / test maxmicro_bounds_an_instant ... ok` | pass |
| C14 | `run apioptions / test a_smaller_trtol_takes_more_steps ... ok` | pass |
| C14 | `run apioptions / test a_run_past_max_steps_fails_and_succeeds_when_raised ... ok` | pass |
| C15 | `run deviation_temp / test temp::temp_res ... ok` | pass |
| C16 | `run deviation_temp / test temp::temp_resistor_at_the_default_temperature ... ok` | pass |
| C17 | `run apilib / test table::tests::a_transfer_table_has_three_rows_in_order ... ok` | pass |
| C18 | `run newparity / test tf_divider ... ok` | pass |
| C19 | `run apilib / test request::tests::tf_and_pz_need_input_and_output ... ok` | pass |
| C20 | `run apianalyses / test tf_input_must_be_a_voltage_source ... ok` | pass |
| C21 | `run apianalyses / test tf_output_naming_nothing_is_e0801 ... ok` | pass |
| C22 | `run apilib / test table::tests::roots_list_poles_then_zeros ... ok` | pass |
| C23 | `run newparity / test pz_lowpass ... ok` | pass |
| C24 | `run apianalyses / test pz_of_a_circuit_without_poles_fails ... ok` | pass |
| C25 | `run apilib / test request::tests::tf_and_pz_need_input_and_output ... ok` | pass |
| C26 | `run apilib / test table::tests::a_sensitivity_table_has_a_row_per_with_respect_to ... ok` | pass |
| C27 | `run deviation_sensitivity / test sensitivity::sens_divider ... ok` | pass |
| C28 | `run apilib / test request::tests::sensitivity_needs_a_non_empty_with_respect_to ... ok` | pass |
| C29 | `run apianalyses / test analyses::sensitivity_with_respect_to_naming_nothing_is_e0801 ... ok` | pass |
| C30 | `run apianalyses / test analyses::sensitivity_of_a_discrete_net_is_refused ... ok` | pass |
| C31 | `run apianalyses / test pss_gives_one_period_of_rows ... ok` | pass |
| C32 | `run apianalyses / test pss_on_a_grid_gives_the_grid_rows ... ok` | pass |
| C33 | `run apianalyses / test pss_starts_its_orbit_at_tstab ... ok` | pass |
| C34 | `run newparity / test pss_rc ... ok` | pass |
| C35 | `run apilib / test request::tests::pss_needs_a_positive_period_and_a_non_negative_tstab ... ok` | pass |
| C36 | `run apianalyses / test pss_that_does_not_converge_fails ... ok` | pass |
| C37 | `run apianalyses / test a_pss_plot_draws_its_rows ... ok` | pass |
| C38 | `run clianalyses / test each_new_analysis_prints_header_records_and_table ... ok` | pass |
| C39 | `run clianalyses / test each_new_analysis_writes_csv ... ok` | pass |
| C40 | `run apilib / test request::tests::plot_is_refused_for_tf_pz_and_sensitivity ... ok` | pass |
| C41 | `run apilib / test request::tests::the_eight_analysis_names ... ok` | pass |
| C42 | `run apimeta / test a_param_prints_its_value_in_every_row ... ok` | pass |
| C43 | `run apimeta / test the_flow_of_a_single_flow_contribution_prints ... ok` | pass |
| C44 | `run apimeta / test a_flow_of_several_contributions_of_two_terminals_is_what_enters_the_first ... ok` | pass |
| C45 | `run apimeta / test metadata_lists_every_param_with_type_value_where_and_structural ... ok` | pass |
| C46 | `run apimeta / test metadata_lists_ports_and_streams ... ok` | pass |
| C47 | `run apimeta / test metadata_runs_no_analysis ... ok` | pass |
| C48 | `run cliinfo / test info_prints_params_ports_and_streams ... ok` | pass |
| C49 | `run cliinfo / test info_of_a_broken_design_prints_diagnostics_and_exits_1 ... ok` | pass |
| C50 | `run apihost / test a_drive_at_zero_is_the_initial_value ... ok` | pass |
| C51 | `run apihost / test a_drive_later_fires_a_reaction_at_its_time ... ok` | pass |
| C52 | `run apihost / test driving_a_carrier_that_is_not_a_top_input_is_e0804 ... ok` | pass |
| C53 | `run apihost / test a_drive_of_the_wrong_type_is_e0802 ... ok` | pass |
| C54 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C55 | `run apihost / test a_set_at_zero_applies_before_the_analysis ... ok` | pass |
| C56 | `run apihost / test a_timed_set_applies_after_the_step_to_its_time ... ok` | pass |
| C57 | `run apilib / test session::tests::set_at_refuses_a_structural_param_after_the_start_before_the_run ... ok` | pass |
| C58 | `run apihost / test a_negative_at_is_e0806 ... ok` | pass |
| C59 | `run apihost / test a_timed_set_failing_where_is_e0802 ... ok` | pass |
| C60 | `run apihost / test subscribe_before_the_run_narrows_the_streams ... ok` | pass |
| C61 | `run apihost / test subscribe_after_the_run_is_e0805 ... ok` | pass |
| C62 | `run clirun / test run::a_fatal_run_prints_its_message_and_exits_1 ... ok` | pass |
| C63 | `run clicommands / test commands::test_prints_fail_fatal_with_the_message ... ok` | pass |
| C64 | `run apilib / test verdict::tests::a_finish_record_does_not_fail_the_verdict ... ok` | pass |
| C65 | `run apilib / test verdict::tests::the_last_record_of_each_target_is_kept_in_first_seen_order ... ok` | pass |
| C66 | `run clicommands / test test_prints_target_margins_after_the_run_line ... ok` | pass |
| C67 | `run apilib / test verdict::tests::a_negative_margin_does_not_fail ... ok` | pass |
| C68 | `run apidigital / test a_digital_only_transient_reaches_its_stop ... ok` | pass |
| C69 | `run apidigital / test a_digital_only_grid_holds_net_values ... ok` | pass |
| C70 | `run apidigital / test a_digital_only_run_ended_by_finish_is_ok ... ok` | pass |
| C71 | `run clibook / test blinky_runs_to_its_stop_in_the_book ... ok` | pass |
| C72 | `run apilib / test params::tests::a_set_derives_its_children ... ok` | pass |
| C73 | `run apiderived / test a_sweep_recomputes_the_child_at_each_point ... ok` | pass |
| C74 | `run apiderived / test a_timed_set_recomputes_at_the_same_instant ... ok` | pass |
| C75 | `run apiderived / test a_refused_set_leaves_the_param_the_circuit_reads_as_it_was ... ok` | pass |
| C76 | `run apiderived / test a_set_neither_elaborates_nor_compiles ... ok` | pass |
| C77 | `run apiderived / test derived::the_scenario_2_probe_prints_three_quarters ... ok` | pass |
| C78 | `run apiderived / test a_body_let_reads_the_new_param ... ok` | pass |
| C79 | `run apiderived / test a_definition_is_recomputed_at_the_set ... ok` | pass |
| C80 | `run apilib / test params::tests::a_derived_param_cannot_be_set_directly ... ok` | pass |
| C81 | `run apilib / test params::tests::the_interpreter_refuses_a_set_others_derive_from ... ok` | pass |
| C82 | `run apilib / test params::tests::no_set_gives_the_folded_constants ... ok` | pass |
| C83 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok` | pass |
| C84 | `run deviation_corpus / test corpus::every_twin_has_a_circuit_and_a_test ... ok` | pass |
| C85 | `run deviation_temp / test temp::temp_res ... ok` | pass |
| C86 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C87 | `run clibook / test the_chapter_runs_each_new_analysis ... ok` | pass |
| C88 | `run clibook / test blinky_runs_to_its_stop_in_the_book ... ok` | pass |
| C89 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C90 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C91 | `run root / test the_root_runs_tf_a_drive_and_a_timed_set ... ok` | pass |
| C92 | `run solverbounds / test an_operating_point_past_max_rounds_fails_naming_the_bound ... ok` | pass |
| C93 | `run solverbounds / test an_instant_past_the_microstep_bound_fails_naming_it ... ok` | pass |
| C94 | `run planlib / test netlist::tests::with_microsteps_reaches_the_builder ... ok` | pass |
| C95 | `run solverhost / test write_net_before_a_run_is_an_initial_value ... ok` | pass |
| C96 | `run solverhost / test a_scheduled_write_commits_at_its_time ... ok` | pass |
| C97 | `run baseline / test parity_divider_op_dc ... ok` | pass |
| C98 | `run planlib / test derive::tests::a_chain_derives_top_down ... ok` | pass |
| C99 | `run transpile / test compiled_derive_evaluates_the_placement_expression ... ok` | pass |
| C100 | `run paritylib / test ngspice::tests::print_lines_parse_to_named_values ... ok` | pass |
| C101 | `run paritylib / test contract::tests::new_domains_carry_a_rationale ... ok` | pass |
| C102 | `run apiderived / test a_method_call_placement_derives_through_a_param_flag ... ok` | pass |
| C103 | `run apiderived / test a_method_call_placement_derives_at_each_sweep_point ... ok` | pass |
| C104 | `run apiderived / test a_method_call_placement_derives_in_a_timed_set ... ok` | pass |
| C105 | `run apiderived / test the_interpreter_refuses_a_set_a_method_call_placement_derives_from ... ok` | pass |
| C106 | `run planlib / test derive::tests::every_form_that_holds_an_operand_reports_the_params_it_reads ... ok` | pass |
| C107 | `run apiderived / test a_timed_set_derives_against_the_sets_due_before_it ... ok` | pass |
| C108 | `run apiderived / test a_timed_set_given_out_of_time_order_derives_in_time_order ... ok` | pass |
| C109 | `run apiderived / test metadata_lists_a_derived_param_at_the_value_the_run_uses ... ok` | pass |
| C110 | `run apiderived / test a_param_no_pin_holds_prints_the_value_the_run_used ... ok` | pass |
| C111 | `run apireach / test an_operating_point_moves_with_temp_and_nodeset ... ok` | pass |
| C112 | `run apireach / test a_dc_sweep_moves_with_temp_and_nodeset ... ok` | pass |
| C113 | `run apireach / test an_ac_sweep_moves_with_temp_and_nodeset ... ok` | pass |
| C114 | `run apireach / test a_transient_moves_with_temp_and_nodeset ... ok` | pass |
| C115 | `run apireach / test a_transfer_function_moves_with_temp_and_nodeset ... ok` | pass |
| C116 | `run apireach / test the_poles_move_with_temp_and_nodeset ... ok` | pass |
| C117 | `run apireach / test a_sensitivity_moves_with_temp_and_nodeset ... ok` | pass |
| C118 | `run apireach / test a_periodic_steady_state_moves_with_temp_and_nodeset ... ok` | pass |
| C119 | `run apianalyses / test a_pss_orbit_that_does_not_close_at_the_step_says_so ... ok` | pass |
| C120 | `run deviation_temp / test temp::temp_resistor_through_a_session ... ok` | pass |
| C121 | `run newparity / test tf_divider_through_a_session ... ok` | pass |
| C122 | `run newparity / test pz_lowpass_through_a_session ... ok` | pass |
| C123 | `run deviation_sensitivity / test sensitivity::sensitivity_divider_through_a_session ... ok` | pass |
| C124 | `run newparity / test pss_rc_through_a_session ... ok` | pass |
| C125 | `run deviation / test the_table_covers_every_twin ... ok` | pass |
| C126 | `run apiderived / test a_timed_set_whose_derived_child_fails_where_is_refused ... ok` | pass |
| C127 | `run apihost / test an_action_past_the_stop_is_e0806_at_the_call ... ok` | pass |
| Build | `cargo build -p piperine-solver -p piperine-plan -p piperine-transpile -p piperine-api -p piperine -p piperine-` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries` | pass |

## Output

`Run apilib` - exit 0

```
test verdict::tests::a_negative_margin_does_not_fail ... ok
test verdict::tests::a_record_of_another_stream_never_decides ... ok
test verdict::tests::a_fatal_record_fails_the_verdict_with_its_message ... ok
test request::tests::pss_needs_a_positive_period_and_a_non_negative_tstab ... ok
test verdict::tests::a_verdict_counts_checks_and_keeps_only_the_failed_as_they_arrive ... ok
test verdict::tests::the_last_record_of_each_target_is_kept_in_first_seen_order ... ok
test verdict::tests::only_a_false_pass_fails_a_check ... ok
test request::tests::tolerance_keys_must_be_positive ... ok
test request::tests::option_keys_are_read_for_every_analysis ... ok
test session::tests::set_at_refuses_a_structural_param_after_the_start_before_the_run ... ok

test result: ok. 79 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/70504ba1e17960f1/out/piperine_api-70504ba1e17960f1)
```

`Run clilib` - exit 0

```
test render::json::tests::each_value_kind_has_its_json ... ok
test render::table::tests::a_table_is_left_aligned_two_spaces_no_trailing_space ... ok
test cli::tests::a_nodeset_flag_without_equals_exits_2 ... ok
test cli::tests::a_param_is_kept_as_text_for_its_type ... ok
test render::svg::tests::the_same_plot_is_the_same_bytes ... ok
test render::svg::tests::each_axis_has_ticks_labels_and_a_title ... ok
test render::svg::tests::one_path_per_signal_with_its_name_and_a_legend ... ok
test cli::tests::every_run_key_has_its_flag ... ok
test cli::tests::every_command_is_built ... ok
test render::diagnostic::tests::a_diagnostic_has_code_file_line_and_excerpt ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/347f65d050084153/out/piperine_cli-347f65d050084153)
```

`Run apioptions` - exit 0

```
test options::a_nodeset_seeds_the_operating_point_and_keeps_its_solution ... ok
test options::tolerance_keys_reach_the_context ... ok
test options::a_run_past_max_steps_fails_and_succeeds_when_raised ... ok
test options::temp_is_celsius_read_by_temperature ... ok
test options::maxmicro_bounds_an_instant ... ok
test options::resolution_rounds_an_at_to_its_tick ... ok
test options::a_twenty_second_transient_runs_at_the_default_resolution ... ok
test options::maxrounds_bounds_the_operating_point ... ok
test options::a_hundred_second_transient_runs_at_the_default_resolution ... ok
test options::an_hour_long_transient_runs_at_the_default_resolution ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 21 filtered out; finished in 12.62s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/params/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/16afcd1c7955be25/out/params-16afcd1c7955be25)
```

`Run deviation_temp` - exit 0

```
running 3 tests
test temp::temp_res ... ok
test temp::temp_resistor_at_the_default_temperature ... ok
test temp::temp_resistor_through_a_session ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 3.10s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run newparity` - exit 0

```
sens_divider d v(mid) / d v1.dc on interp: ngspice 7.4999999997e-1, piperine 7.499999999716068e-1, deviation 1.606825783539989e-12
pss_rc on rust: worst deviation 3.033089847868098e-4 V at 2.040000000000001e-6 s (closed form 8.807970779778823e-1, orbit 8.808036600740278e-1), 3 shooting iterations, residual 4.0111097776573956e-10
tf_divider gain on interp: ngspice 7.5e-1, piperine 7.5e-1, deviation 0e0
tf_divider output_resistance on interp: ngspice 7.5e2, piperine 7.5e2, deviation 0e0
tf_divider input_resistance on interp: ngspice 4e3, piperine 4e3, deviation 0e0
sens_divider d v(mid) / d r1.r on rust: ngspice -1.874998125e-3, piperine -1.874999999262883e-3, deviation 1.874262882915756e-9
sens_divider d v(mid) / d r2.r on rust: ngspice 6.2499937497e-4, piperine 6.24999999902324e-4, deviation 6.249323239882615e-10
sens_divider d v(mid) / d v1.dc on rust: ngspice 7.4999999997e-1, piperine 7.499999999716068e-1, deviation 1.606825783539989e-12
pz_lowpass pole(1) re on rust: ngspice -8.888888889e2, piperine -8.888888888888888e2, deviation 1.1111183084722143e-8
pz_lowpass pole(1) im on rust: ngspice 0e0, piperine 0e0, deviation 0e0
pz_lowpass zero(1) re on rust: ngspice -2e3, piperine -2.0000000000000002e3, deviation 2.2737367544323206e-13
pz_lowpass zero(1) im on rust: ngspice 0e0, piperine 0e0, deviation 0e0
tf_divider gain on rust: ngspice 7.5e-1, piperine 7.5e-1, deviation 0e0
tf_divider output_resistance on rust: ngspice 7.5e2, piperine 7.5e2, deviation 0e0
tf_divider input_resistance on rust: ngspice 4e3, piperine 4e3, deviation 0e0
```

`Run apianalyses` - exit 0

```
test analyses::tf_output_naming_nothing_is_e0801 ... ok
test analyses::pss_on_a_grid_gives_the_grid_rows ... ok
test analyses::params_are_set_in_order_table_then_flags ... ok
test analyses::tf_input_must_be_a_voltage_source ... ok
test analyses::the_rc_corner_is_minus_3_db_and_minus_45_degrees ... ok
test analyses::pss_starts_its_orbit_at_tstab ... ok
test analyses::the_diode_sweep_has_37_rows ... ok
test analyses::the_divider_mid_is_7_5_on_both_backends ... ok
test analyses::the_rc_step_follows_one_minus_exp_on_both_backends ... ok
test analyses::a_where_holds_at_equality_and_reads_the_other_params ... ok

test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 13.50s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/analyses/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/32ac21a814f871cd/out/analyses-32ac21a814f871cd)
```

`Run deviation_sensitivity` - exit 0

```
running 2 tests
test sensitivity::sensitivity_divider_through_a_session ... ok
test sensitivity::sens_divider ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 55 filtered out; finished in 1.75s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run clianalyses` - exit 0

```
running 4 tests
test analyses::a_noise_run_prints_one_row_per_frequency_then_the_total ... ok
test analyses::the_new_keys_have_flags ... ok
test analyses::each_new_analysis_writes_csv ... ok
test analyses::each_new_analysis_prints_header_records_and_table ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 102 filtered out; finished in 5.29s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run apimeta` - exit 0

```
running 8 tests
test metadata::a_flow_of_several_contributions_is_e0801 ... ok
test metadata::metadata_lists_every_param_with_type_value_where_and_structural ... ok
test metadata::metadata_runs_no_analysis ... ok
test metadata::a_field_of_an_element_of_an_array_of_bundles_is_named_element_first ... ok
test metadata::the_flow_of_a_single_flow_contribution_prints ... ok
test metadata::a_param_prints_its_value_in_every_row ... ok
test metadata::metadata_lists_ports_and_streams ... ok
test metadata::a_bundle_field_is_named_by_its_dotted_path ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 5.60s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run cliinfo` - exit 0

```
running 2 tests
test info::info_prints_params_ports_and_streams ... ok
test info::info_of_a_broken_design_prints_diagnostics_and_exits_1 ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 104 filtered out; finished in 0.44s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run apihost` - exit 0

```
test host_actions::a_timed_set_applies_after_the_step_to_its_time ... ok
test host_actions::a_drive_of_the_wrong_type_is_e0802 ... ok
test host_actions::an_undriven_top_input_keeps_its_initial_value ... ok
test host_actions::driving_a_carrier_that_is_not_a_top_input_is_e0804 ... ok
test host_actions::a_drive_later_fires_a_reaction_at_its_time ... ok
test host_actions::a_negative_at_is_e0806 ... ok
test host_actions::a_timed_set_failing_where_is_e0802 ... ok
test host_actions::an_action_past_the_stop_is_e0806_at_the_call ... ok
test host_actions::a_drive_at_zero_is_the_initial_value ... ok
test host_actions::subscribe_before_the_run_narrows_the_streams ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 48 filtered out; finished in 9.28s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/f2e8c353f6cafc30/out/host-f2e8c353f6cafc30)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.29s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run clirun` - exit 0

```
test run::run_prints_header_records_blank_line_and_table ... ok
test run::the_project_flag_uses_that_directory_and_never_searches ... ok
test run::a_fatal_run_prints_its_message_and_exits_1 ... ok
test run::an_array_of_carriers_prints_by_element_and_whole_in_every_format ... ok
test run::run_of_a_top_with_a_node_port_is_e0810 ... ok
test run::number_widths_print_exactly_in_every_format ... ok
test run::run_prints_the_fatal_line_and_exits_1 ... ok
test run::records_stay_when_the_analysis_fails ... ok
test run::param_of_an_integer_from_the_command_line_reads_from_the_start ... ok
test run::stdout_is_the_same_from_two_caches_and_two_directories ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 14.46s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run clicommands` - exit 0

```
test commands::test_prints_target_margins_after_the_run_line ... ok
test commands::build_prints_one_line_per_run ... ok
test commands::a_second_build_is_cached_and_compiles_nothing ... ok
test commands::test_prints_fail_and_the_failing_records ... ok
test commands::test_prints_pass_with_the_check_count ... ok
test commands::the_last_line_counts_and_the_exit_code_follows ... ok
test commands::a_new_project_checks_runs_and_tests ... ok
test commands::test_runs_every_run_or_the_named_ones ... ok
test commands::clean_cache_removes_the_compiled_cache ... ok
test commands::verbose_prints_a_source_path_that_exists ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 64 filtered out; finished in 13.86s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run apidigital` - exit 0

```
running 4 tests
test digital_only::a_digital_only_transient_reaches_its_stop ... ok
test digital_only::a_digital_only_grid_holds_net_values ... ok
test digital_only::a_digital_only_run_ended_by_finish_is_ok ... ok
test digital_only::a_finish_ends_the_run_ok_when_the_sim_stream_is_not_kept ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 22 filtered out; finished in 3.08s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/records/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/63d2c8e8c034f3fa/out/records-63d2c8e8c034f3fa)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test the_chapter_shows_the_session_options ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 36.07s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run apiderived` - exit 0

```
test derived::a_set_neither_elaborates_nor_compiles ... ok
test derived::a_timed_set_derives_against_the_sets_due_before_it ... ok
test derived::a_timed_set_recomputes_at_the_same_instant ... ok
test derived::the_interpreter_refuses_a_set_a_method_call_placement_derives_from ... ok
test derived::a_timed_set_whose_derived_child_fails_where_is_refused ... ok
test derived::a_body_let_reads_the_new_param ... ok
test derived::a_child_failing_where_refuses_the_set ... ok
test derived::metadata_lists_a_derived_param_at_the_value_the_run_uses ... ok
test derived::a_param_no_pin_holds_prints_the_value_the_run_used ... ok
test derived::the_scenario_2_probe_prints_three_quarters ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 44 filtered out; finished in 9.09s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/f2e8c353f6cafc30/out/host-f2e8c353f6cafc30)
```

`Run twins` - exit 0

```
running 6 tests
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test the_three_op_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.76s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run deviation_corpus` - exit 0

```
running 8 tests
test corpus::a_literal_tolerance_in_a_parity_target_is_reported ... ok
test corpus::tests_ngspice_holds_no_twin ... ok
test corpus::the_guards_report_planted_text ... ok
test corpus::no_parity_target_compares_against_a_literal ... ok
test corpus::every_twin_has_its_files_in_one_scenario_directory ... ok
test corpus::a_scenario_with_benches_holds_a_manifest ... ok
test corpus::every_twin_has_a_circuit_and_a_test ... ok
test corpus::the_layout_guards_report_planted_trees ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run root` - exit 0

```
running 1 test
test the_root_runs_tf_a_drive_and_a_timed_set ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.24s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running crates/piperine-api/tests/root_surface/host_ii.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/ca7f221b924d0084/out/host_ii-ca7f221b924d0084)
```

`Run solverbounds` - exit 0

```
running 4 tests
test session_bounds::an_instant_past_the_microstep_bound_fails_naming_it ... ok
test session_bounds::max_rounds_defaults_to_twenty ... ok
test session_bounds::an_operating_point_past_max_rounds_fails_naming_the_bound ... ok
test session_bounds::microsteps_default_to_a_thousand ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 47 filtered out; finished in 0.00s

   Compiling piperine-solver v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-solver)
    Finished `test` profile [unoptimized] target(s) in 1.87s
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6b69bbc5a853fd45/out/host-6b69bbc5a853fd45)
```

`Run planlib` - exit 0

```
running 6 tests
test derive::tests::a_constant_placement_is_no_binding ... ok
test derive::tests::a_chain_derives_top_down ... ok
test derive::tests::a_derived_child_param_is_a_binding_of_its_parent ... ok
test derive::tests::every_form_that_holds_an_operand_reports_the_params_it_reads ... ok
test netlist::tests::with_microsteps_reaches_the_builder ... ok
test netlist::tests::with_time_point_rule_reaches_the_digital_engine ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Compiling piperine-plan v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-plan)
    Finished `test` profile [unoptimized] target(s) in 0.63s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/96a6f78dd8bf8bd0/out/piperine_plan-96a6f78dd8bf8bd0)
```

`Run solverhost` - exit 0

```
running 2 tests
test host_writes::write_net_before_a_run_is_an_initial_value ... ok
test host_writes::a_scheduled_write_commits_at_its_time ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6b69bbc5a853fd45/out/host-6b69bbc5a853fd45)
```

`Run baseline` - exit 0

```
running 6 tests
test parity_divider_op_dc ... ok
test parity_mixed_signal_dc_settle ... ok
test parity_digital_scheduler_snapshot ... ok
test parity_diode_dc_point ... ok
test parity_rlc_ac_resonant_peak ... ok
test parity_rc_transient ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Compiling piperine-solver v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-solver)
    Finished `test` profile [unoptimized] target(s) in 0.76s
     Running tests/parity_baseline.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/13ffaf08b56d1f87/out/parity_baseline-13ffaf08b56d1f87)
```

`Run transpile` - exit 0

```
running 2 tests
test derive::the_source_holds_one_derive_function_per_binding ... ok
test derive::compiled_derive_evaluates_the_placement_expression ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 1.14s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/print/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/02ae0cac36d6a80f/out/print-02ae0cac36d6a80f)
```

`Run paritylib` - exit 0

```
test scenario::trace::tests::decay_time_constant_recovers_an_exponential ... ok
test golden::tests::a_wrong_row_count_names_both_counts ... ok
test golden::tests::an_export_is_found_with_or_without_data_suffix ... ok
test scenario::trace::tests::between_keeps_half_open_windows_and_an_empty_window_panics_naming_it ... ok
test waveform::tests::a_time_outside_the_result_is_none ... ok
test scenario::run::tests::a_completed_run_keeps_every_record_in_delivery_order ... ok
test scenario::stimulus::tests::a_stimulus_is_applied_to_the_session_and_its_drives_and_sets_land ... ok
test scenario::run::tests::a_failed_run_is_kept_as_its_message_and_the_others_still_run ... ok
test scenario::stimulus::tests::a_refused_action_is_returned_naming_it ... ok
test scenario::run::tests::each_run_builds_in_its_own_directory ... ok

test result: ok. 49 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.84s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/31627c12650abb92/out/piperine_parity-31627c12650abb92)
```

`Run apireach` - exit 0

```
running 8 tests
test option_reach::an_ac_sweep_moves_with_temp_and_nodeset ... ok
test option_reach::a_sensitivity_moves_with_temp_and_nodeset ... ok
test option_reach::a_transfer_function_moves_with_temp_and_nodeset ... ok
test option_reach::an_operating_point_moves_with_temp_and_nodeset ... ok
test option_reach::a_dc_sweep_moves_with_temp_and_nodeset ... ok
test option_reach::a_periodic_steady_state_moves_with_temp_and_nodeset ... ok
test option_reach::a_transient_moves_with_temp_and_nodeset ... ok
test option_reach::the_poles_move_with_temp_and_nodeset ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 31 filtered out; finished in 3.16s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/params/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/16afcd1c7955be25/out/params-16afcd1c7955be25)
```

`Run deviation` - exit 0

```
running 1 test
test deviation::the_table_covers_every_twin ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 56 filtered out; finished in 36.52s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```
