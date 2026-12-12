# analog-operators proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 132 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run spartial / test ddx_of_the_diode_current_is_its_conductance ... ok` | pass |
| C2 | `run spartial / test ddx_against_the_reversed_branch_is_minus_one ... ok` | pass |
| C3 | `run irops / test probes_of_other_branches_are_held_constant ... ok` | pass |
| C3 | `run spartial / test ddx_of_single_node_probes_against_a_branch_is_zero ... ok` | pass |
| C4 | `run spartial / test ddx_against_a_flow_probe_gives_its_factor ... ok` | pass |
| C5 | `run irops / test limit_is_transparent_to_ddx ... ok` | pass |
| C5 | `run spartial / test ddx_differentiates_through_limit ... ok` | pass |
| C6 | `run irops / test results_of_other_instances_are_held_constant ... ok` | pass |
| C7 | `run typeops / test ddx_against_a_non_probe_is_e0451 ... ok` | pass |
| C8 | `run typeops / test ddx_outside_analog_or_read_by_a_definition_is_e0450 ... ok` | pass |
| C9 | `run spartial / test an_ac_sweep_takes_ddx_at_the_operating_point ... ok` | pass |
| C10 | `run partran / test tran::delay_tline ... ok` | pass |
| C11 | `run sdelay / test delay::before_delay_the_delay_reads_the_operating_point ... ok` | pass |
| C12 | `run sdelay / test an_operating_point_and_a_zero_delay_give_the_input ... ok` | pass |
| C13 | `run sdelay / test delay::a_varying_delay_reads_back_delay_and_max_while_delay_exceeds_it ... ok` | pass |
| C13 | `run tops / test operators::the_delay_terms_clamp_delay_to_max ... ok` | pass |
| C14 | `run elabops / test operators::a_delay_without_max_whose_delay_varies_is_e0452 ... ok` | pass |
| C15 | `run sdelay / test delay::a_negative_delay_or_a_non_positive_max_fails_with_e0453 ... ok` | pass |
| C15 | `run tops / test the_delay_function_faults_453 ... ok` | pass |
| C16 | `run parac / test ac::delay_transmission_line_ac ... ok` | pass |
| C17 | `run snoise / test a_noise_source_is_zero_outside_a_noise_sweep_and_never_reads_its_density ... ok` | pass |
| C18 | `run snoise / test one_source_read_twice_is_fully_correlated ... ok` | pass |
| C19 | `run snoise / test two_sources_add_their_powers ... ok` | pass |
| C20 | `run snoise / test noise::a_density_reading_frequency_is_evaluated_at_each_sweep_frequency ... ok` | pass |
| C21 | `run snoise / test noise_through_ddt_and_delay_takes_their_response ... ok` | pass |
| C22 | `run snoise / test a_negative_density_fails_with_e0454_naming_the_frequency ... ok` | pass |
| C22 | `run snoise / test a_density_that_is_not_finite_fails_with_e0454_naming_the_frequency ... ok` | pass |
| C22 | `run tops / test the_noise_function_writes_its_density_and_faults_454 ... ok` | pass |
| C23 | `run snoise / test a_reaction_or_an_event_reads_noise_as_zero ... ok` | pass |
| C23 | `run tops / test a_reaction_reads_noise_as_zero ... ok` | pass |
| C24 | `run snoise / test two_sources_sharing_a_name_stay_independent ... ok` | pass |
| C24 | `run report / test two_inputs_sharing_a_name_sum_into_one_series ... ok` | pass |
| C25 | `run snoise / test white_noise_is_a_source_of_its_density ... ok` | pass |
| C26 | `run snoise / test noise::flicker_noise_falls_as_one_over_frequency_to_the_exponent ... ok` | pass |
| C27 | `run elabops / test operators::noise_table_places_with_its_array_param ... ok` | pass |
| C27 | `run subset / test p0001_names_the_construct ... ok` | pass |
| C28 | `run apinoise / test a_noise_run_prints_frequency_onoise_and_the_total ... ok` | pass |
| C28 | `run clianalyses / test a_noise_run_prints_one_row_per_frequency_then_the_total ... ok` | pass |
| C29 | `run apinoise / test an_input_adds_inoise_and_its_total ... ok` | pass |
| C29 | `run report / test the_input_referred_density_divides_by_the_transfer_from_the_input ... ok` | pass |
| C30 | `run apinoise / test the_output_and_input_flags_win_over_the_keys ... ok` | pass |
| C31 | `run apinoise / test a_noise_run_without_output_or_sweep_is_p0010 ... ok` | pass |
| C32 | `run apinoise / test an_output_or_input_that_names_nothing_is_e0801 ... ok` | pass |
| C33 | `run apinoise / test a_key_of_another_analysis_is_p0010_in_a_noise_run ... ok` | pass |
| C34 | `run snoise / test analysis_noise_is_true_and_ac_stim_zero_in_a_noise_run ... ok` | pass |
| C35 | `run apinoise / test the_library_returns_rows_totals_and_group_densities ... ok` | pass |
| C35 | `run apinoise / test report::the_report_takes_roots_groups_by_name_else_instance_and_carries_the_totals ... ok` | pass |
| C36 | `run parnoise / test noise_rc ... ok` | pass |
| C37 | `run parnoise / test noise_switch ... ok` | pass |
| C37 | `run parnoise / test noise_switch_open_agrees_with_ngspice ... ok` | pass |
| C38 | `run parnoise / test noise_diode ... ok` | pass |
| C39 | `run parnoise / test noise_twins_run_and_print_the_skip_line_without_ngspice ... ok` | pass |
| C40 | `run ssession / test simparam_reads_the_run_entry_else_its_default ... ok` | pass |
| C41 | `run ssession / test simparam_reads_the_options_by_their_key_names ... ok` | pass |
| C42 | `run apisession / test a_name_the_run_lacks_reads_none ... ok` | pass |
| C43 | `run ssession / test simparam_runs_in_a_definition_and_a_selector_with_one_value ... ok` | pass |
| C44 | `run clioptions / test simparam_flag_is_repeatable_and_a_non_number_is_p0010 ... ok` | pass |
| C44 | `run apioptions / test a_simparam_entry_naming_an_option_is_p0010 ... ok` | pass |
| C45 | `run apioptions / test a_run_key_tnom_is_refused ... ok` | pass |
| C46 | `run clioptions / test a_tnom_flag_is_refused ... ok` | pass |
| C47 | `run apisession / test the_session_hands_its_options_and_entries_to_the_circuit ... ok` | pass |
| C47 | `run parop / test op::tnom_res ... ok` | pass |
| C48 | `run parop / test op::tnom_res ... ok` | pass |
| C49 | `run straces / test a_trace_writes_one_record_per_evaluation_with_path_analysis_instant_and_iteration ... ok` | pass |
| C50 | `run straces / test traces_of_a_rejected_step_stay ... ok` | pass |
| C51 | `run straces / test an_ac_or_noise_sweep_writes_no_trace_beyond_its_operating_point ... ok` | pass |
| C52 | `run straces / test a_trace_under_an_if_writes_only_when_executed ... ok` | pass |
| C52 | `run tops / test a_trace_writes_its_watch_only_where_it_executes ... ok` | pass |
| C53 | `run typeops / test a_site_reached_from_analog_writing_sim_or_checks_is_e0603 ... ok` | pass |
| C54 | `run apitraces / test traces_are_recorded_only_for_a_named_stream ... ok` | pass |
| C55 | `run straces / test a_trace_changes_no_solution ... ok` | pass |
| C56 | `run apinatures / test a_potential_abstol_of_one_millivolt_reaches_its_node ... ok` | pass |
| C57 | `run apinatures / test a_flow_abstol_of_one_nanoampere_reaches_its_branch ... ok` | pass |
| C71 | `run apinatures / test a_nature_only_tightens_the_session_abstol_of_a_branch ... ok` | pass |
| C58 | `run apinatures / test compatible_natures_take_the_smaller_abstol_and_the_divider_holds ... ok` | pass |
| C59 | `run apinatures / test natures_with_different_flow_names_at_a_port_are_e0251 ... ok` | pass |
| C60 | `run frozen / test the_interpreter_refuses_each_analog_operator_by_name ... ok` | pass |
| C61 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok` | pass |
| C61 | `run tgolden / test the_five_core_bodies_print_as_the_golden_files ... ok` | pass |
| C61 | `run planops / test a_body_without_a_new_form_keeps_its_shape ... ok` | pass |
| C62 | `run contract / test contract::tests::the_five_contracts_carry_bounds_and_rationale ... ok` | pass |
| C62 | `run corpus / test corpus::every_twin_has_a_circuit_and_a_test ... ok` | pass |
| C63 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C63 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C63 | `run inventory / test every_block_of_the_book_has_one_row ... ok` | pass |
| C64 | `run sslew / test slew_limits_an_ideal_step_to_its_rate ... ok` | pass |
| C64 | `run retake / test a_crossing_made_by_a_jump_retakes_the_step ... ok` | pass |
| C64 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C65 | `run report / test a_flow_output_reads_amperes_per_root_hertz ... ok` | pass |
| C66 | `run apinoise / test a_design_with_no_noise_source_prints_zero_and_succeeds ... ok` | pass |
| C67 | `run spartial / test ddx_of_an_expression_that_reads_no_probe_is_zero ... ok` | pass |
| C68 | `run elabops / test a_field_type_conflict_across_trace_sites_is_e0605 ... ok` | pass |
| C69 | `run typeops / test a_value_of_another_type_given_to_delay_or_noise_is_a_type_mismatch ... ok` | pass |
| C72 | `run retake / test a_crossing_made_by_a_step_that_reads_a_settle_commit_retakes_it ... ok` | pass |
| C72 | `run retake / test a_second_round_retake_runs_settle_once_and_delivers_its_settle_commits ... ok` | pass |
| C72 | `run retake / test the_first_step_after_an_operating_point_that_holds_a_settle_commit_is_first_order ... ok` | pass |
| C72 | `run digital / test a_reopened_instant_settles_at_its_last_microstep ... ok` | pass |
| C72 | `run digital / test a_firing_after_a_reopened_instant_is_due_at_the_next_microstep ... ok` | pass |
| C73 | `run spartial / test ddx_differentiates_through_a_fn_and_a_fn_it_calls ... ok` | pass |
| C73 | `run spartial / test ddx_of_two_calls_of_one_fn_reads_each_calls_arguments ... ok` | pass |
| C73 | `run spartial / test ddx_through_a_fn_that_returns_early_follows_the_branch_the_operating_point_takes ... ok` | pass |
| C73 | `run spartial / test ddx_through_a_fn_that_assigns_in_the_branches_of_an_if_follows_the_branch_taken ... ok` | pass |
| C73 | `run spartial / test ddx_through_a_fn_that_assigns_is_the_derivative_of_the_last_value ... ok` | pass |
| C73 | `run spartial / test ddx_through_a_fn_with_a_constant_loop_unrolls_it ... ok` | pass |
| C73 | `run spartial / test ddx_through_a_fn_reads_an_option_and_a_str_parameter ... ok` | pass |
| C73 | `run spartial / test ddx_through_a_method_a_generic_fn_a_recursion_and_a_handle ... ok` | pass |
| C73 | `run spartial / test ddx_through_a_method_of_a_struct_reads_the_field_of_its_receiver ... ok` | pass |
| C73 | `run spartial / test an_integer_cast_in_an_analog_term_runs_without_a_digital_form ... ok` | pass |
| C73 | `run elabops / test ddx_through_a_fn_call_expands_the_call_and_differentiates_its_body ... ok` | pass |
| C73 | `run elabops / test a_fn_with_statements_is_run_symbolically_inside_a_ddx ... ok` | pass |
| C73 | `run elabops / test a_fn_form_with_no_finite_symbolic_reading_is_a_call_of_the_differentiator_inside_a_ddx ... ok` | pass |
| C74 | `run spartial / test ddx_against_the_flow_of_a_branch_with_no_potential_contribution_is_zero ... ok` | pass |
| C74 | `run spartial / test ddx_against_a_flow_with_no_potential_contribution_reads_the_expression ... ok` | pass |
| C74 | `run elabops / test ddx_against_the_flow_of_a_branch_with_no_potential_contribution_is_the_literal_zero ... ok` | pass |
| C74 | `run elabops / test ddx_against_a_flow_with_no_potential_contribution_differentiates_the_expression ... ok` | pass |
| C78 | `run elabops / test an_ac_stim_read_by_a_noise_density_a_delay_input_or_a_ddx_value_is_a_site_of_the_body ... o` | pass |
| C78 | `run spartial / test an_ac_stim_read_by_a_ddx_is_a_constant_of_the_derivative ... ok` | pass |
| C78 | `run spartial / test ddx_of_an_ac_stim_alone_is_zero_and_the_site_still_runs ... ok` | pass |
| C78 | `run spartial / test an_ac_stim_read_by_a_ddt_state_compiles_and_reads_zero_at_the_operating_point ... ok` | pass |
| C78 | `run sdelay / test a_delayed_stimulus_is_the_phasor_turned_by_the_delay ... ok` | pass |
| C78 | `run snoise / test analysis_noise_is_true_and_ac_stim_zero_in_a_noise_run ... ok` | pass |
| C75 | `run snoise / test a_let_reading_a_limit_is_a_density_input ... ok` | pass |
| C75 | `run sdelay / test a_let_reading_a_limit_is_a_delay_input ... ok` | pass |
| C76 | `run elabops / test operators::a_definition_or_an_at_argument_reaching_frequency_through_a_fn_is_refused_by_the` | pass |
| C77 | `run straces / test a_trace_written_through_a_fn_is_the_trace_of_its_call ... ok` | pass |
| C77 | `run tevents / test an_emit_reached_from_analog_through_a_fn_checks ... ok` | pass |
| C70 | `run numerics / test the_power_law_integral_is_exact_on_power_laws ... ok` | pass |
| C70 | `run report / test the_band_total_integrates_the_density_as_ngspice_does ... ok` | pass |
| C70 | `run abinoise / test test_per_source_noise_reporting_and_conservation ... ok` | pass |
| Build | `cargo build -p piperine-language -p piperine-ir -p piperine-plan -p piperine-transpile -p piperine-interpreter` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |
| Build | `cargo test -p piperine-repository-guards --test boundaries` | pass |

## Output

`Run spartial` - exit 0

```
test partial::an_ac_stim_read_by_a_ddx_is_a_constant_of_the_derivative ... ok
test partial::ddx_through_a_fn_that_assigns_is_the_derivative_of_the_last_value ... ok
test partial::ddx_of_an_ac_stim_alone_is_zero_and_the_site_still_runs ... ok
test partial::ddx_through_a_method_of_a_struct_reads_the_field_of_its_receiver ... ok
test partial::ddx_through_a_fn_reads_an_option_and_a_str_parameter ... ok
test partial::ddx_through_a_fn_that_assigns_in_the_branches_of_an_if_follows_the_branch_taken ... ok
test partial::ddx_through_a_fn_with_a_constant_loop_unrolls_it ... ok
test partial::ddx_against_a_flow_with_no_potential_contribution_reads_the_expression ... ok
test partial::ddx_through_a_fn_that_returns_early_follows_the_branch_the_operating_point_takes ... ok
test partial::ddx_through_a_method_a_generic_fn_a_recursion_and_a_handle ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 47 filtered out; finished in 4.95s

    Finished `test` profile [unoptimized] target(s) in 0.33s
     Running tests/source_behavior/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/0647a2a853560f50/out/source_behavior-0647a2a853560f50)
```

`Run irops` - exit 0

```
test operators::probes_of_other_branches_are_held_constant ... ok
test operators::the_reversed_probe_and_a_flow_have_their_own_rule ... ok
test operators::results_of_other_instances_are_held_constant ... ok
test operators::a_call_a_block_with_lets_and_a_second_derivative_differentiate ... ok
test operators::each_form_differentiates_by_the_rule_of_its_row ... ok
test operators::a_partial_derivative_is_recorded_printed_and_round_tripped ... ok
test operators::a_trace_site_is_built_checked_printed_and_round_tripped ... ok
test operators::a_delay_site_is_built_checked_printed_and_round_tripped ... ok
test operators::a_session_parameter_is_built_checked_printed_and_round_tripped ... ok
test operators::a_noise_source_is_built_checked_printed_and_round_tripped ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 133 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run typeops` - exit 0

```
running 6 tests
test analog_operators::ddx_outside_analog_or_read_by_a_definition_is_e0450 ... ok
test analog_operators::ddx_against_a_non_probe_is_e0451 ... ok
test analog_operators::ddx_types_against_a_potential_or_a_flow_probe ... ok
test analog_operators::a_value_of_another_type_given_to_delay_or_noise_is_a_type_mismatch ... ok
test analog_operators::delay_noise_and_simparam_type_and_wait_for_lowering ... ok
test analog_operators::a_site_reached_from_analog_writing_sim_or_checks_is_e0603 ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 66 filtered out; finished in 2.43s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 1.25s
     Running tests/types_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/05d0cfe41110113e/out/types_analog-05d0cfe41110113e)
```

`Run partran` - exit 0

```
test tran::delay_tline ... ok
test tran::tran_floor ... ok
test tran::uic_rc ... ok
test tran::tran_jump ... ok
test tran::tran_corner ... ok
test tran::tran_clipper ... ok
test tran::uic_rc_runs_and_prints_the_skip_line_without_ngspice ... ok
test tran::tran_rc_with_a_scaled_derivative ... ok
test tran::tran_rc ... ok
test tran::tran_dq ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 8.46s

    Finished `test` profile [unoptimized] target(s) in 0.17s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run sdelay` - exit 0

```
running 6 tests
test delay::a_delayed_stimulus_is_the_phasor_turned_by_the_delay ... ok
test delay::a_negative_delay_or_a_non_positive_max_fails_with_e0453 ... ok
test delay::a_let_reading_a_limit_is_a_delay_input ... ok
test delay::before_delay_the_delay_reads_the_operating_point ... ok
test delay::a_varying_delay_reads_back_delay_and_max_while_delay_exceeds_it ... ok
test delay::an_operating_point_and_a_zero_delay_give_the_input ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 4.78s

    Finished `test` profile [unoptimized] target(s) in 0.17s
     Running tests/source_behavior/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/0647a2a853560f50/out/source_behavior-0647a2a853560f50)
```

`Run tops` - exit 0

```
running 6 tests
test operators::the_delay_terms_clamp_delay_to_max ... ok
test operators::a_reaction_reads_noise_as_zero ... ok
test operators::a_trace_writes_its_watch_only_where_it_executes ... ok
test operators::a_session_parameter_reads_its_pin_or_none ... ok
test operators::the_noise_function_writes_its_density_and_faults_454 ... ok
test operators::the_delay_function_faults_453 ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out; finished in 10.18s

    Finished `test` profile [unoptimized] target(s) in 0.14s
     Running tests/analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/da0fc60832f01751/out/analog-da0fc60832f01751)
```

`Run elabops` - exit 0

```
test operators::one_delay_call_is_one_site_however_often_it_is_read ... ok
test operators::ddx_lowers_to_its_derivative_and_is_recorded ... ok
test operators::a_fn_with_statements_is_run_symbolically_inside_a_ddx ... ok
test operators::ddx_against_a_flow_with_no_potential_contribution_differentiates_the_expression ... ok
test operators::a_definition_or_an_at_argument_reaching_frequency_through_a_fn_is_refused_by_the_checker ... ok
test operators::simparam_lowers_to_one_session_parameter_per_name ... ok
test operators::a_fn_form_with_no_finite_symbolic_reading_is_a_call_of_the_differentiator_inside_a_ddx ... ok
test operators::an_ac_stim_read_by_a_noise_density_a_delay_input_or_a_ddx_value_is_a_site_of_the_body ... ok
test operators::a_delay_without_max_whose_delay_varies_is_e0452 ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 35 filtered out; finished in 3.95s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 0.71s
     Running tests/elab_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2bc09a24bfc47a27/out/elab_analog-2bc09a24bfc47a27)
```

`Run parac` - exit 0

```
running 3 tests
test ac::delay_transmission_line_ac ... ok
test ac::ac_rc_with_a_scaled_derivative ... ok
test ac::ac_rc ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 4.01s

    Finished `test` profile [unoptimized] target(s) in 0.16s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run snoise` - exit 0

```
test noise::a_density_reading_frequency_is_evaluated_at_each_sweep_frequency ... ok
test noise::a_reaction_or_an_event_reads_noise_as_zero ... ok
test noise::two_sources_add_their_powers ... ok
test noise::a_let_reading_a_limit_is_a_density_input ... ok
test noise::one_source_read_twice_is_fully_correlated ... ok
test noise::white_noise_is_a_source_of_its_density ... ok
test noise::a_density_that_is_not_finite_fails_with_e0454_naming_the_frequency ... ok
test noise::noise_through_ddt_and_delay_takes_their_response ... ok
test noise::analysis_noise_is_true_and_ac_stim_zero_in_a_noise_run ... ok
test noise::a_noise_source_is_zero_outside_a_noise_sweep_and_never_reads_its_density ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 21 filtered out; finished in 11.87s

    Finished `test` profile [unoptimized] target(s) in 0.14s
     Running tests/source_io/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/af5aee2ccab53838/out/source_io-af5aee2ccab53838)
```

`Run report` - exit 0

```
running 7 tests
test noise_report::two_inputs_sharing_a_name_sum_into_one_series ... ok
test noise_report::a_term_output_adds_its_direct_noise_to_the_circuit_path ... ok
test noise_report::an_input_with_no_stimulus_is_refused_by_name ... ok
test noise_report::the_band_total_integrates_the_density_as_ngspice_does ... ok
test noise_report::a_flow_output_reads_amperes_per_root_hertz ... ok
test noise_report::a_differential_output_reads_the_pair ... ok
test noise_report::the_input_referred_density_divides_by_the_transfer_from_the_input ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.13s
     Running tests/analyses/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/47af3454c89e5e47/out/analyses-47af3454c89e5e47)
```

`Run subset` - exit 0

```
running 4 tests
test subset::unreached_items_are_not_reported ... ok
test subset::std_types_outside_the_subset_are_p0001 ... ok
test subset::a_construct_outside_the_subset_is_p0001 ... ok
test subset::p0001_names_the_construct ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 68 filtered out; finished in 0.64s

   Compiling piperine-language v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-language)
    Finished `test` profile [unoptimized] target(s) in 1.01s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run apinoise` - exit 0

```
test noise::the_output_and_input_flags_win_over_the_keys ... ok
test noise::a_noise_run_without_output_or_sweep_is_p0010 ... ok
test noise::a_key_of_another_analysis_is_p0010_in_a_noise_run ... ok
test noise::ground_spellings::a_node_named_like_a_ground_alias_is_an_output ... ok
test noise::ground_spellings::a_ground_alias_naming_nothing_is_e0801_naming_gnd ... ok
test noise::resolution::an_output_or_input_that_names_nothing_is_e0801 ... ok
test noise::run::the_library_returns_rows_totals_and_group_densities ... ok
test noise::run::a_design_with_no_noise_source_prints_zero_and_succeeds ... ok
test noise::run::an_input_adds_inoise_and_its_total ... ok
test noise::run::a_noise_run_prints_frequency_onoise_and_the_total ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out; finished in 5.04s

    Finished `test` profile [unoptimized] target(s) in 0.18s
     Running tests/params/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/16afcd1c7955be25/out/params-16afcd1c7955be25)
```

`Run clianalyses` - exit 0

```
running 4 tests
test analyses::a_noise_run_prints_one_row_per_frequency_then_the_total ... ok
test analyses::the_new_keys_have_flags ... ok
test analyses::each_new_analysis_writes_csv ... ok
test analyses::each_new_analysis_prints_header_records_and_table ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 102 filtered out; finished in 8.71s

    Finished `test` profile [unoptimized] target(s) in 0.15s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run parnoise` - exit 0

```
running 6 tests
test noise::noise_diode_at_one_kilohertz_is_the_hand_derived_density ... ok
test noise::noise_diode ... ok
test noise::noise_rc ... ok
test noise::noise_switch ... ok
test noise::noise_switch_open_agrees_with_ngspice ... ok
test noise::noise_twins_run_and_print_the_skip_line_without_ngspice ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 51 filtered out; finished in 9.92s

    Finished `test` profile [unoptimized] target(s) in 0.16s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run ssession` - exit 0

```
running 3 tests
test session::simparam_reads_the_run_entry_else_its_default ... ok
test session::simparam_reads_the_options_by_their_key_names ... ok
test session::simparam_runs_in_a_definition_and_a_selector_with_one_value ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 31 filtered out; finished in 5.55s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/source_io/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/af5aee2ccab53838/out/source_io-af5aee2ccab53838)
```

`Run apisession` - exit 0

```
running 2 tests
test session_parameters::a_name_the_run_lacks_reads_none ... ok
test session_parameters::the_session_hands_its_options_and_entries_to_the_circuit ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 37 filtered out; finished in 5.13s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/params/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/16afcd1c7955be25/out/params-16afcd1c7955be25)
```

`Run clioptions` - exit 0

```
test options::an_existing_csv_is_replaced ... ok
test options::records_go_to_the_file_as_json_lines_and_not_to_stdout ... ok
test options::a_passing_check_is_hidden_a_failing_one_shown_and_all_checks_shows_both ... ok
test options::csv_writes_the_table_and_prints_wrote ... ok
test options::a_relative_output_path_is_under_the_project ... ok
test options::the_divider_with_second_resistance_at_one_kiloohm_gives_5 ... ok
test options::simparam_flag_is_repeatable_and_a_non_number_is_p0010 ... ok
test options::the_stream_flag_keeps_only_that_stream ... ok
test options::a_long_transient_at_the_default_resolution_lands_its_crossings ... ok
test options::a_param_is_checked_at_equality_and_against_the_others ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 87 filtered out; finished in 16.33s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run apioptions` - exit 0

```
test options::the_time_point_rule_is_a_host_option_with_no_run_key ... ok
test options::tolerance_keys_reach_the_context ... ok
test options::a_run_past_max_steps_fails_and_succeeds_when_raised ... ok
test options::temp_is_celsius_read_by_temperature ... ok
test options::resolution_rounds_an_at_to_its_tick ... ok
test options::maxmicro_bounds_an_instant ... ok
test options::a_hundred_second_transient_runs_at_the_default_resolution ... ok
test options::maxrounds_bounds_the_operating_point ... ok
test options::a_twenty_second_transient_runs_at_the_default_resolution ... ok
test options::an_hour_long_transient_runs_at_the_default_resolution ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 21 filtered out; finished in 20.17s

    Finished `test` profile [unoptimized] target(s) in 0.15s
     Running tests/params/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/16afcd1c7955be25/out/params-16afcd1c7955be25)
```

`Run parop` - exit 0

```
running 7 tests
test op::diode_rs ... ok
test op::isrc_r ... ok
test op::divider ... ok
test op::diode_series_resistance_runs_and_prints_the_skip_line_without_ngspice ... ok
test op::tnom_res ... ok
test op::diode_series ... ok
test op::diode_series_resistance_with_series_resistance_zero_merges_and_matches_resistor_and_diode ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 50 filtered out; finished in 10.01s

    Finished `test` profile [unoptimized] target(s) in 0.18s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run straces` - exit 0

```
running 7 tests
test traces::traces_of_a_rejected_step_stay ... ok
test traces::traces_are_recorded_only_for_a_named_stream ... ok
test traces::a_trace_writes_one_record_per_evaluation_with_path_analysis_instant_and_iteration ... ok
test traces::a_trace_under_an_if_writes_only_when_executed ... ok
test traces::an_ac_or_noise_sweep_writes_no_trace_beyond_its_operating_point ... ok
test traces::a_trace_changes_no_solution ... ok
test traces::a_trace_written_through_a_fn_is_the_trace_of_its_call ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 27 filtered out; finished in 8.48s

    Finished `test` profile [unoptimized] target(s) in 0.18s
     Running tests/source_io/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/af5aee2ccab53838/out/source_io-af5aee2ccab53838)
```

`Run apitraces` - exit 0

```
running 1 test
test traces::traces_are_recorded_only_for_a_named_stream ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 25 filtered out; finished in 53.10s

    Finished `test` profile [unoptimized] target(s) in 0.20s
     Running tests/records/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/63d2c8e8c034f3fa/out/records-63d2c8e8c034f3fa)
```

`Run apinatures` - exit 0

```
running 5 tests
test natures::a_nature_only_tightens_the_session_abstol_of_a_branch ... ok
test natures::natures_with_different_flow_names_at_a_port_are_e0251 ... ok
test natures::a_flow_abstol_of_one_nanoampere_reaches_its_branch ... ok
test natures::compatible_natures_take_the_smaller_abstol_and_the_divider_holds ... ok
test natures::a_potential_abstol_of_one_millivolt_reaches_its_node ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 66 filtered out; finished in 0.66s

    Finished `test` profile [unoptimized] target(s) in 0.97s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run frozen` - exit 0

```
test frozen::a_param_of_another_type_is_refused_naming_the_transpiled_backend ... ok
test frozen::a_table_expression_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_operator_by_name ... ok
test frozen::each_generics_form_is_refused_by_name ... ok
test frozen::an_analog_body_without_new_forms_still_runs_on_the_interpreter ... ok
test frozen::the_interpreter_refuses_each_analog_structure_form_by_name ... ok
test frozen::each_number_width_is_refused_by_name ... ok
test frozen::the_level_nodes_are_refused_by_name ... ok
test frozen::each_composite_values_form_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_new_form_by_name ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run twins` - exit 0

```
running 6 tests
test the_three_op_twins_run_on_both_backends ... ok
test the_sweep_and_transient_twins_run_on_both_backends ... ok
test the_two_backends_print_the_same_bytes ... ok
test tran_rc_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_long_run ... ok
test every_twin_prints_the_bytes_it_printed_before_the_move ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 35.59s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run tgolden` - exit 0

```
running 7 tests
test a_keyword_identifier_is_raw_and_the_abi_name_is_not ... ok
test a_body_without_analog_prints_no_terms_function ... ok
test every_item_sits_under_its_path_and_origin ... ok
test the_five_core_bodies_print_as_the_golden_files ... ok
test each_function_is_a_generic_fn_and_each_body_a_device_mod ... ok
test transpiling_twice_gives_the_same_bytes ... ok
test a_design_with_nothing_to_run_has_no_module ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.85s

    Finished `test` profile [unoptimized] target(s) in 0.15s
     Running tests/golden.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/f541f6c57ca46f75/out/golden-f541f6c57ca46f75)
```

`Run planops` - exit 0

```
running 7 tests
test operators_shape::a_body_without_a_new_form_keeps_its_shape ... ok
test operators_shape::the_netlist_hands_its_session_parameters_to_the_builder ... ok
test operators_shape::a_session_parameter_is_a_named_global_optional_pin ... ok
test operators_shape::a_trace_site_is_a_trace_watch_written_by_terms ... ok
test operators_shape::a_delay_site_has_its_pin_terms_and_maximum ... ok
test operators_shape::a_delay_without_a_maximum_bounds_the_history_by_delay ... ok
test operators_shape::a_noise_source_is_an_input_with_its_density_function ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 53 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/shape/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/51d8e75802b97161/out/shape-51d8e75802b97161)
```

`Run contract` - exit 0

```
running 8 tests
test contract::tests::holds_is_abstol_plus_reltol_of_the_larger ... ok
test contract::tests::phase_is_gated_on_the_magnitude_floor ... ok
test contract::tests::the_five_contracts_carry_bounds_and_rationale ... ok
test contract::tests::two_zeros_are_accepted ... ok
test contract::tests::a_rejection_names_the_ngspice_version ... ok
test contract::tests::the_noise_contract_carries_its_bound_and_rationale ... ok
test contract::tests::new_domains_carry_a_rationale ... ok
test contract::tests::a_rejection_names_point_values_bound_and_rationale ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 41 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.18s
     Running unittests src/lib.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/31627c12650abb92/out/piperine_parity-31627c12650abb92)
```

`Run corpus` - exit 0

```
running 8 tests
test corpus::tests_ngspice_holds_no_twin ... ok
test corpus::the_guards_report_planted_text ... ok
test corpus::a_literal_tolerance_in_a_parity_target_is_reported ... ok
test corpus::no_parity_target_compares_against_a_literal ... ok
test corpus::a_scenario_with_benches_holds_a_manifest ... ok
test corpus::every_twin_has_its_files_in_one_scenario_directory ... ok
test corpus::the_layout_guards_report_planted_trees ... ok
test corpus::every_twin_has_a_circuit_and_a_test ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 49 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.19s
     Running tests/parity/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/1d03376dbe69469d/out/parity-1d03376dbe69469d)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.15s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run clibook` - exit 0

```
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_chapter_shows_the_session_options ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_chapter_runs_each_new_analysis ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints has been running for over 60 seconds
test the_rc_output_blocks_are_what_the_binary_prints has been running for over 60 seconds
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 62.20s

    Finished `test` profile [unoptimized] target(s) in 0.19s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run inventory` - exit 0

```
test inventory_guard::the_owner_and_disputed_rules_name_what_they_break ... ok
test inventory_guard::the_guard_names_a_block_without_a_row_and_a_row_naming_no_test ... ok
test inventory_guard::the_gaps_guard_names_a_missing_and_an_extra_row ... ok
test inventory_guard::a_model_across_blocks_names_one_test ... ok
test inventory_guard::every_block_of_the_book_has_one_row ... ok
test inventory_guard::refused_rows_and_gaps_section_11_agree ... ok
test inventory_guard::run_rows_name_tests_that_run_their_model ... ok
test inventory_guard::every_row_names_an_existing_test ... ok
test inventory_guard::the_book_uses_no_removed_name ... ok
test inventory_guard::the_book_reads_every_block ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 0.24s

    Finished `test` profile [unoptimized] target(s) in 0.13s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run sslew` - exit 0

```
running 1 test
test slew::slew_limits_an_ideal_step_to_its_rate ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 68 filtered out; finished in 2.76s

    Finished `test` profile [unoptimized] target(s) in 0.16s
     Running tests/source_behavior/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/0647a2a853560f50/out/source_behavior-0647a2a853560f50)
```

`Run retake` - exit 0

```
running 7 tests
test jump_retake::a_step_that_reads_no_jump_never_retakes ... ok
test jump_retake::the_first_step_after_an_operating_point_that_holds_a_settle_commit_is_first_order ... ok
test jump_retake::a_crossing_made_by_a_jump_retakes_the_step ... ok
test jump_retake::a_crossing_made_by_a_step_that_reads_a_settle_commit_retakes_it ... ok
test jump_retake::endless_retakes_fail_with_e0504 ... ok
test jump_retake::a_second_round_retake_runs_settle_once_and_delivers_its_settle_commits ... ok
test jump_retake::a_retaken_step_is_never_rejected_by_the_jump_estimate_whatever_the_time_constant ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 107 filtered out; finished in 0.46s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/transient/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/f490955e1df165dc/out/transient-f490955e1df165dc)
```

`Run digital` - exit 0

```
test instant::a_settle_commit_with_an_advancing_delay_is_an_ordinary_commit ... ok
test instant::a_reopened_instant_settles_at_its_last_microstep ... ok
test instant::settle_records_carry_the_last_microstep_index ... ok
test instant::start_commits_initializers_and_fires_start ... ok
test instant::the_last_plain_commit_of_a_microstep_is_the_value ... ok
test instant::start_at_commits_initial_value_at_its_tick ... ok
test instant::an_instant_reports_boundary_fired_and_final ... ok
test instant::the_traced_instant_of_section_15_1 ... ok
test instant::two_commits_to_one_net_settle_to_one_write ... ok
test instant::an_instant_that_never_goes_quiet_is_e0501_naming_the_nets ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 88 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run tevents` - exit 0

```
test events::an_event_outside_an_event_position_is_e0441 ... ok
test events::negating_an_event_outside_a_guard_or_body_is_e0440 ... ok
test events::an_operand_of_another_type_in_a_commit_is_e0432 ... ok
test events::settle_is_an_event_in_every_event_position ... ok
test events::cross_or_at_outside_an_event_position_is_e0443 ... ok
test events::an_event_reads_as_a_bool_in_a_reaction_body ... ok
test events::event_expressions_are_typed ... ok
test events::settle_outside_an_event_position_is_e0441 ... ok
test events::emit_where_it_is_not_allowed_is_e0601 ... ok
test events::cross_takes_ttol_and_etol_by_position_and_by_name ... ok

test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 39 filtered out; finished in 10.61s

    Finished `test` profile [unoptimized] target(s) in 0.12s
     Running tests/types_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/05d0cfe41110113e/out/types_analog-05d0cfe41110113e)
```

`Run numerics` - exit 0

```
running 5 tests
test noise_numerics::the_power_law_integral_is_exact_on_power_laws ... ok
test noise_numerics::a_zero_density_takes_the_plain_rectangle ... ok
test noise_numerics::a_term_linearization_carries_its_unknown_and_noise_partials ... ok
test noise_numerics::a_stimulus_column_carries_its_partials_and_phase ... ok
test noise_numerics::the_power_law_integral_tracks_a_two_pole_sum_against_a_fine_trapezoid ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.05s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/numerics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-analog-solver/a0aadc5853ea4d94/out/numerics-a0aadc5853ea4d94)
```

`Run abinoise` - exit 0

```
running 3 tests
test abi_noise::a_resistor_divider_has_its_thermal_noise_on_devices ... ok
test abi_noise::test_per_source_noise_reporting_and_conservation ... ok
test abi_noise::a_shared_noise_input_cancels_across_the_pair ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/abi_devices/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/fa409bc180a145bf/out/abi_devices-fa409bc180a145bf)
```
