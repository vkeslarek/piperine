# params-and-io proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 114 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run sourceparams / test an_integer_param_runs_with_its_value ... ok` | pass |
| C2 | `run elabparams / test an_integer_param_is_bound_and_read ... ok` | pass |
| C3 | `run elabparams / test params::count_as_f64_reaches_the_contribution ... ok` | pass |
| C4 | `run apisession / test a_param_flag_is_read_by_the_params_type_before_the_run ... ok` | pass |
| C5 | `run clirun / test param_of_an_integer_from_the_command_line_reads_from_the_start ... ok` | pass |
| C6 | `run bookdigital / test the_debouncer_pwm_and_pwm_check_print_their_records ... ok` | pass |
| C7 | `run sourceparams / test an_enum_param_runs_its_arm ... ok` | pass |
| C8 | `run elabparams / test an_enum_param_selects_its_arm ... ok` | pass |
| C9 | `run apisession / test an_enum_param_set_by_variant_name ... ok` | pass |
| C10 | `run apisession / test an_unknown_variant_is_e0802_listing_the_variants ... ok` | pass |
| C11 | `run elabparams / test an_option_param_left_out_is_none ... ok` | pass |
| C12 | `run elabparams / test an_option_param_bound_to_a_value_is_some ... ok` | pass |
| C13 | `run sourceparams / test every_read_of_an_option_param_gives_the_bound_case ... ok` | pass |
| C14 | `run apisession / test an_option_param_set_to_a_value_or_none ... ok` | pass |
| C15 | `run elabinstances / test a_placement_through_a_module_param_places_its_template ... ok` | pass |
| C16 | `run elabinstances / test a_parent_binding_replaces_the_template ... ok` | pass |
| C17 | `run typesmodules / test a_param_block_on_a_placement_through_a_param_is_e0361 ... ok` | pass |
| C18 | `run elabinstances / test a_template_leaving_a_required_param_unbound_is_e0319 ... ok` | pass |
| C19 | `run typesmodules / test a_template_of_another_module_is_e0180_naming_both ... ok` | pass |
| C20 | `run elabinstances / test the_pom_keeps_the_placement_through_the_param_and_the_ir_the_module ... ok` | pass |
| C21 | `run interp / test a_param_of_another_type_is_refused_naming_the_transpiled_backend ... ok` | pass |
| C22 | `run typesvalues / test a_mismatch_no_row_names_is_e0180_naming_both_types ... ok` | pass |
| C23 | `run speccodes / test no_source_spells_p0002 ... ok` | pass |
| C24 | `run typesvalues / test a_param_hiding_a_function_is_e0180_with_a_note_at_the_function ... ok` | pass |
| C25 | `run clibook / test no_book_listing_prints_p0002 ... ok` | pass |
| C26 | `run typesvalues / test an_as_between_types_without_a_row_is_e0182 ... ok` | pass |
| C27 | `run typesvalues / test a_call_through_a_function_value_with_the_wrong_arity_is_e0141 ... ok` | pass |
| C28 | `run elabvalues / test a_const_reading_a_run_value_is_e0188 ... ok` | pass |
| C29 | `run apisources / test a_dc_source_sets_the_port_at_the_operating_point ... ok` | pass |
| C30 | `run apisources / test a_pwl_source_lands_on_every_corner ... ok` | pass |
| C31 | `run sourcehost / test a_host_driven_rc_matches_ac_rc_in_ac ... ok` | pass |
| C32 | `run apisources / test a_timed_source_change_is_a_jump ... ok` | pass |
| C33 | `run apisources / test an_undriven_node_port_is_e0810 ... ok` | pass |
| C34 | `run elabentry_entry_points / test entry_points::a_top_value_input_is_e0811 ... ok` | pass |
| C35 | `run elabentry_entry_points / test entry_points::a_top_value_input_is_e0811 ... ok` | pass |
| C36 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C37 | `run elabfiles / test include_str_reads_the_file_beside_the_source ... ok` | pass |
| C38 | `run typesvalues / test include_str_outside_a_const_is_e0610 ... ok` | pass |
| C39 | `run elabfiles / test an_unreadable_file_is_e0612_naming_the_path ... ok` | pass |
| C40 | `run elabfiles / test a_file_that_is_not_utf8_is_e0613_with_the_offset ... ok` | pass |
| C41 | `run elabfiles / test a_changed_file_needs_a_new_elaboration ... ok` | pass |
| C42 | `run elabfiles / test parse_table_reads_64_rows_in_order ... ok` | pass |
| C43 | `run elabfiles / test parse_hex_reads_words_at_their_addresses ... ok` | pass |
| C44 | `run elabfiles / test a_table_of_the_wrong_shape_is_e0614_naming_file_and_row ... ok` | pass |
| C45 | `run elabfiles / test a_token_that_is_not_a_real_is_e0706 ... ok` | pass |
| C46 | `run sourcetables / test linear_table_model_is_the_interpolation_at_op_and_dc_sweep ... ok` | pass |
| C47 | `run sourcetables / test discrete_control_gives_the_closest_sample ... ok` | pass |
| C48 | `run sourcetables / test cubic_reproduces_a_cubic_polynomial ... ok` | pass |
| C49 | `run sourcetables / test tables::extrapolation_capacitance_and_inductance_at_each_end ... ok` | pass |
| C50 | `run sourcetables / test tables::extrapolation_error_outside_is_e0705 ... ok` | pass |
| C51 | `run elabfiles / test a_bad_control_string_is_e0703 ... ok` | pass |
| C52 | `run elabfiles / test non_increasing_abscissae_are_e0704 ... ok` | pass |
| C53 | `run sourcetables / test the_table_diode_passes_the_partials_verifier ... ok` | pass |
| C54 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C55 | `run clicommands / test commands::fmt_check_passes_on_every_standard_library_file ... ok` | pass |
| C56 | `run clicommands / test fmt_check_passes_in_examples_buck ... ok` | pass |
| C57 | `run stdgalleries / test every_gallery_fence_is_in_the_formatters_form ... ok` | pass |
| C58 | `run msformat / test formatting_keeps_the_printed_tree_of_every_shipped_source ... ok` | pass |
| C59 | `run typesvalues / test a_borrow_outside_a_call_argument_is_not_e0102 ... ok` | pass |
| C60 | `run runerrors / test a_division_by_zero_under_known_control_fails_the_run_with_e0105 ... ok` | pass |
| C61 | `run typesvalues / test a_named_emitting_fn_where_emit_is_not_allowed_is_e0122 ... ok` | pass |
| C62 | `run elabanalog / test a_quantity_attribute_outside_the_three_is_e0204 ... ok` | pass |
| C63 | `run elabanalog / test equal_access_names_are_e0205 ... ok` | pass |
| C64 | `run typesmodules / test an_expression_on_a_carrier_port_that_is_not_in_is_e0315 ... ok` | pass |
| C65 | `run typesmodules / test an_instance_without_a_result_used_as_a_value_is_e0333 ... ok` | pass |
| C66 | `run typesstructure / test an_attribute_a1_does_not_list_is_e0904 ... ok` | pass |
| C67 | `run speccodes / test this_features_codes_are_all_raised ... ok` | pass |
| C68 | `run typescarriers / test a_probe_on_a_childs_private_node_is_e0244 ... ok` | pass |
| C69 | `run typesresults / test a_continuous_result_read_where_probes_are_not_allowed_is_e0354 ... ok` | pass |
| C70 | `run hygiene / test retired_unknown_codes_are_raised_nowhere ... ok` | pass |
| C71 | `run speccodes / test every_spec_code_is_raised_or_owned ... ok` | pass |
| C72 | `run speccodes / test every_owned_code_names_its_owner_and_construct ... ok` | pass |
| C73 | `run speccodes / test no_owned_code_is_raised ... ok` | pass |
| C74 | `run speccodes / test this_features_codes_are_all_raised ... ok` | pass |
| C75 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C76 | `run elabparams / test an_integer_default_converts_with_as ... ok` | pass |
| C77 | `run typesmodules / test an_option_param_read_as_a_number_is_e0180 ... ok` | pass |
| C78 | `run apisources / test a_node_port_tied_to_gnd_inside_is_still_refused_undriven ... ok` | pass |
| C79 | `run elabfiles / test one_file_named_twice_is_read_once ... ok` | pass |
| C80 | `run elabfiles / test an_infinite_row_value_is_e0706 ... ok` | pass |
| C81 | `run elabfiles / test files::a_one_row_table_under_discrete_control_is_e0704 ... ok` | pass |
| C82 | `run elabvalues / test a_const_that_depends_on_itself_is_e0188 ... ok` | pass |
| C83 | `run sourcehost / test a_host_driven_rc_step_matches_tran_rc ... ok` | pass |
| C84 | `run sourcehost / test a_host_pwl_into_the_rc_matches_tran_pwl_rc ... ok` | pass |
| C85 | `run clirun / test run_of_a_top_with_a_node_port_is_e0810 ... ok` | pass |
| C86 | `run elabanalog / test a_non_positive_abstol_is_e0204 ... ok` | pass |
| C87 | `run typesstructure / test a_listed_attribute_on_the_wrong_item_is_e0904 ... ok` | pass |
| C88 | `run typesresults / test an_event_result_outside_an_event_position_is_e0354 ... ok` | pass |
| C89 | `run typesvalues / test a_named_solve_reading_fn_in_a_const_is_e0122 ... ok` | pass |
| C90 | `run runerrors / test an_unwrap_of_none_under_known_control_fails_the_run_with_e0105 ... ok` | pass |
| C91 | `run elabentry_entry_points / test entry_points::a_top_node_port_gets_one_host_source_instance ... ok` | pass |
| C92 | `run elabentry_entry_points / test entry_points::the_pom_keeps_a_top_with_node_ports_as_written ... ok` | pass |
| C93 | `run typesmodules / test a_module_typed_param_takes_a_template ... ok` | pass |
| C94 | `run apisession / test a_module_typed_param_is_not_set_by_text ... ok` | pass |
| C95 | `run typesvalues / test include_str_in_a_const_is_a_str ... ok` | pass |
| C96 | `run msformat / test format::every_standard_library_file_is_in_the_formatters_form ... ok` | pass |
| C97 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C98 | `run typesmodules / test integer_enum_and_option_params_type_check ... ok` | pass |
| C99 | `run sourceparams / test an_option_param_runs_its_case ... ok` | pass |
| C100 | `run apisession / test an_integer_param_set_by_text_in_range ... ok` | pass |
| C101 | `run bookcorestd / test the_watchdog_builds_with_its_u16_param ... ok` | pass |
| C102 | `run bookinventory / test every_block_of_the_book_has_one_row ... ok` | pass |
| C103 | `run elabfiles / test files::unknown_and_high_impedance_digits_are_e0706_integers_hold_no_unknown ... ok` | pass |
| C104 | `run elabfiles / test an_address_the_text_does_not_write_is_e0614 ... ok` | pass |
| C105 | `run elabfiles / test a_word_that_is_not_hex_is_e0706 ... ok` | pass |
| C106 | `run elabfiles / test too_few_points_for_the_degree_is_e0704 ... ok` | pass |
| C107 | `run irchecks / test a_table_expression_is_built_checked_and_printed ... ok` | pass |
| C108 | `run interp / test a_table_expression_is_refused_by_name ... ok` | pass |
| C109 | `run bookpackages / test the_include_str_table_runs ... ok` | pass |
| C110 | `run bookpackages / test e0610_is_raised_for_include_str_in_a_module ... ok` | pass |
| C111 | `run bookcheatsheet_cheat_sheet / test cheat_sheet::the_files_card_runs ... ok` | pass |
| C112 | `run hygiene_repository_records / test repository_records::gaps_section_10_lists_exactly_the_owned_codes ... ok` | pass |
| Build | `cargo build -p piperine-abi -p piperine-analog-solver -p piperine-digital-solver -p piperine-solver -p piperin` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |

## Output

`Run sourceparams` - exit 0

```
test params::a_body_let_as_a_param_value_sets_the_corner ... ok
test params::a_composite_param_needs_no_repr_and_no_read_by_analog ... ok
test params::an_enum_param_runs_its_arm ... ok
test params::a_unit_enum_with_no_derive_is_a_param ... ok
test params::a_node_initial_value_over_a_param_starts_newton_in_an_operating_point ... ok
test params::an_integer_param_runs_with_its_value ... ok
test params::a_payload_enum_param_runs_its_variant ... ok
test params::an_option_param_runs_its_case ... ok
test params::a_node_initial_value_over_a_param_holds_the_operating_point ... ok
test params::every_read_of_an_option_param_gives_the_bound_case ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 105 filtered out; finished in 3.00s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/source_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/c72a504898e11871/out/source_structure-c72a504898e11871)
```

`Run elabparams` - exit 0

```
test params::count_as_f64_reaches_the_contribution ... ok
test params::a_false_where_is_e0317_with_the_path ... ok
test params::functions_methods_and_logic_fold ... ok
test params::option_param_methods_read_the_bound_case ... ok
test params::an_unbound_option_param_is_none ... ok
test params::an_option_param_left_out_is_none ... ok
test params::division_by_zero_is_infinity_not_an_error ... ok
test params::an_option_param_bound_over_the_parents_param_reads_some_of_it ... ok
test params::an_option_param_bound_to_a_value_is_some ... ok
test params::an_integer_param_is_bound_and_read ... ok

test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 1.81s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run apisession` - exit 0

```
test session::an_integer_out_of_range_is_e0802 ... ok
test session::a_run_compiles_once_and_never_during_an_analysis ... ok
test session::a_refused_text_is_named_as_the_user_wrote_it ... ok
test session::an_option_param_set_to_a_value_or_none ... ok
test session::an_undriven_top_port_without_default_refuses_the_analysis ... ok
test session::a_structural_param_overrides_before_the_run_and_is_refused_during_it ... ok
test session::an_unknown_variant_is_e0802_listing_the_variants ... ok
test session::params_passed_through_a_wrappers_placement_run ... ok
test session::an_integer_above_2_pow_53_is_set_exactly ... ok
test session::a_structural_params_bad_text_is_e0802 ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 49.94s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run clirun` - exit 0

```
test run::the_project_flag_uses_that_directory_and_never_searches ... ok
test run::run_of_a_top_with_a_node_port_is_e0810 ... ok
test run::composites_print_in_each_output_format ... ok
test run::a_fatal_run_prints_its_message_and_exits_1 ... ok
test run::an_array_of_carriers_prints_by_element_and_whole_in_every_format ... ok
test run::run_prints_the_fatal_line_and_exits_1 ... ok
test run::number_widths_print_exactly_in_every_format ... ok
test run::records_stay_when_the_analysis_fails ... ok
test run::param_of_an_integer_from_the_command_line_reads_from_the_start ... ok
test run::stdout_is_the_same_from_two_caches_and_two_directories ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 15.00s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run bookdigital` - exit 0

```
test digital::without_its_delay_the_book_latch_is_a_loop_e0339 ... ok
test digital::the_library_declares_the_monitors_and_never_runs ... ok
test digital::the_phase_detector_runs_assignment_and_events_read_as_bools ... ok
test digital::the_pwm_latches_its_duty_word_at_the_wrap ... ok
test digital::a_pipeline_in_one_reaction_reads_every_register_before_the_edge ... ok
test digital::the_set_reset_latch_needs_no_reaction ... ok
test digital::the_debouncer_pwm_and_pwm_check_print_their_records ... ok
test digital::the_irq_line_runs_on_its_resolved_nature ... ok
test digital::the_emit_prints_the_same_first_in_the_middle_or_last ... ok
test digital::the_four_worked_nets_give_the_tables_of_function_4 ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 332 filtered out; finished in 17.37s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run elabinstances` - exit 0

```
test instances::an_unnamed_placement_is_module_hash_index ... ok
test instances::a_node_initial_value_is_recorded_on_body_and_design ... ok
test instances::a_node_initial_value_that_reads_a_param_is_folded_per_variant ... ok
test instances::a_placement_through_a_module_param_places_its_template ... ok
test instances::electrical_is_lowered_once_with_its_tolerances ... ok
test instances::instances_come_in_pre_order ... ok
test instances::paths_start_at_the_top_module ... ok
test instances::one_body_per_module_one_instance_per_placement ... ok
test instances::the_pom_keeps_the_placement_through_the_param_and_the_ir_the_module ... ok
test instances::signals_are_nodes_and_ports_bind_the_parents ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 174 filtered out; finished in 1.05s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run typesmodules` - exit 0

```
test modules::integer_enum_and_option_params_type_check ... ok
test modules::a_where_on_a_module_or_fn_is_bool ... ok
test modules::an_expression_on_a_carrier_port_that_is_not_in_is_e0315 ... ok
test modules::a_named_connection_that_is_no_trailing_option_input_is_e0140 ... ok
test modules::a_trailing_option_value_input_passed_by_name_binds_it ... ok
test modules::a_placement_checks_nodes_count_and_params ... ok
test modules::ports_and_signals_are_nodes_and_gnd_fits_any ... ok
test modules::params_are_f64_or_bool ... ok
test modules::an_environment_function_in_a_const_context_is_e0323 ... ok
test modules::a_core_primitive_is_checked_where_it_is_written ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 51 filtered out; finished in 0.80s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run interp` - exit 0

```
test frozen::the_interpreter_refuses_each_analog_operator_by_name ... ok
test frozen::each_generics_form_is_refused_by_name ... ok
test frozen::the_level_nodes_are_refused_by_name ... ok
test frozen::a_body_with_an_amended_form_is_rejected_by_name ... ok
test frozen::a_digital_body_is_rejected_by_name ... ok
test frozen::each_number_width_is_refused_by_name ... ok
test frozen::each_composite_values_form_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_structure_form_by_name ... ok
test frozen::an_analog_body_without_new_forms_still_runs_on_the_interpreter ... ok
test frozen::the_interpreter_refuses_each_new_form_by_name ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run typesvalues` - exit 0

```
test values::a_call_takes_its_declared_result ... ok
test values::a_call_through_a_function_value_with_the_wrong_arity_is_e0141 ... ok
test values::diagnostics_come_in_source_order_one_per_expression ... ok
test values::literals_are_f64_or_bool ... ok
test values::comparing_an_enum_without_partial_ord_is_e0180 ... ok
test values::operators_type_as_rust_types_them ... ok
test values::a_named_emitting_fn_where_emit_is_not_allowed_is_e0122 ... ok
test values::include_str_in_a_const_is_a_str ... ok
test values::the_std_pnjlim_checks_clean ... ok
test values::include_str_outside_a_const_is_e0610 ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 57 filtered out; finished in 1.84s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/types_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/e54f3167f144e5d2/out/types_values-e54f3167f144e5d2)
```

`Run speccodes` - exit 0

```
running 5 tests
test codes::every_owned_code_names_its_owner_and_construct ... ok
test codes::no_source_spells_p0002 ... ok
test codes::this_features_codes_are_all_raised ... ok
test codes::no_owned_code_is_raised ... ok
test codes::every_spec_code_is_raised_or_owned ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 26 filtered out; finished in 0.22s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/spec_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d156e94471890845/out/spec_structure-d156e94471890845)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test the_chapter_shows_the_session_options ... ok
test the_cycle_counter_prints_three_pulses ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 36.35s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run elabvalues` - exit 0

```
test values::integers_lower_to_typed_ir ... ok
test values::folded_casts_shifts_and_sums_wrap_as_compiled_code_does ... ok
test values::an_enum_is_its_tag_and_a_match_is_an_if_chain ... ok
test values::an_option_is_a_flag_and_a_payload ... ok
test values::option_rows_lower_on_the_pair ... ok
test values::a_const_that_depends_on_itself_is_e0188 ... ok
test values::numeric_rows_lower_to_methods_and_checked_operations_to_pairs ... ok
test values::a_const_reading_a_run_value_is_e0188 ... ok
test values::a_constant_division_by_zero_is_e0104 ... ok
test values::a_row_that_takes_an_fn_runs_a_functions_name_or_a_closure_variable_as_a_closure_literal ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 64 filtered out; finished in 2.13s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run apisources` - exit 0

```
running 6 tests
test host_sources::a_pwl_source_lands_on_every_corner ... ok
test host_sources::a_node_port_tied_to_gnd_inside_is_still_refused_undriven ... ok
test host_sources::a_dc_source_sets_the_port_at_the_operating_point ... ok
test host_sources::corners_that_do_not_increase_are_e0802_and_need_a_transient ... ok
test host_sources::an_undriven_node_port_is_e0810 ... ok
test host_sources::a_timed_source_change_is_a_jump ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 55 filtered out; finished in 4.22s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/f2e8c353f6cafc30/out/host-f2e8c353f6cafc30)
```

`Run sourcehost` - exit 0

```
running 4 tests
test host::a_host_driven_rc_matches_ac_rc_in_ac ... ok
test host::a_host_square_into_the_rc_matches_tran_square_rc ... ok
test host::a_host_driven_rc_step_matches_tran_rc ... ok
test host::a_host_pwl_into_the_rc_matches_tran_pwl_rc ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 5 filtered out; finished in 3.16s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/source_host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/248f8134464b66e2/out/source_host-248f8134464b66e2)
```

`Run elabentry_entry_points` - exit 0

```
test entry_points::device_bodies_match_the_ir_goldens ... ok
test entry_points::a_top_value_input_is_e0811 ... ok
test entry_points::an_empty_top_is_one_body_and_one_instance ... ok
test entry_points::front_end_diagnostics_are_returned_without_an_ir ... ok
test entry_points::a_top_node_port_gets_one_host_source_instance ... ok
test entry_points::every_diagnostic_has_code_span_and_path ... ok
test entry_points::the_twins_elaborate_without_diagnostics ... ok
test entry_points::elaborating_twice_prints_the_same_text ... ok
test entry_points::a_twin_elaborates_to_a_checked_ir ... ok
test entry_points::the_design_is_unchanged_by_elaboration ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 65 filtered out; finished in 2.68s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/elab_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/3190945ab4cb3444/out/elab_values-3190945ab4cb3444)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.28s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run elabfiles` - exit 0

```
test files::one_file_named_twice_is_read_once ... ok
test files::a_word_that_is_not_hex_is_e0706 ... ok
test files::an_unreadable_file_is_e0612_naming_the_path ... ok
test files::an_address_the_text_does_not_write_is_e0614 ... ok
test files::too_few_points_for_the_degree_is_e0704 ... ok
test files::a_token_that_is_not_a_real_is_e0706 ... ok
test files::parse_hex_reads_words_at_their_addresses ... ok
test files::parse_table_reads_64_rows_in_order ... ok
test files::unknown_and_high_impedance_digits_are_e0706_integers_hold_no_unknown ... ok
test files::a_bad_control_string_is_e0703 ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 176 filtered out; finished in 3.22s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```

`Run sourcetables` - exit 0

```
running 6 tests
test tables::cubic_reproduces_a_cubic_polynomial ... ok
test tables::discrete_control_gives_the_closest_sample ... ok
test tables::the_table_diode_passes_the_partials_verifier ... ok
test tables::extrapolation_capacitance_and_inductance_at_each_end ... ok
test tables::extrapolation_error_outside_is_e0705 ... ok
test tables::linear_table_model_is_the_interpolation_at_op_and_dc_sweep ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out; finished in 2.47s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/source_io/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/af5aee2ccab53838/out/source_io-af5aee2ccab53838)
```

`Run clicommands` - exit 0

```
test commands::a_second_build_is_cached_and_compiles_nothing ... ok
test commands::test_prints_target_margins_after_the_run_line ... ok
test commands::build_prints_one_line_per_run ... ok
test commands::test_prints_fail_and_the_failing_records ... ok
test commands::a_new_project_checks_runs_and_tests ... ok
test commands::test_prints_pass_with_the_check_count ... ok
test commands::the_last_line_counts_and_the_exit_code_follows ... ok
test commands::test_runs_every_run_or_the_named_ones ... ok
test commands::verbose_prints_a_source_path_that_exists ... ok
test commands::clean_cache_removes_the_compiled_cache ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 64 filtered out; finished in 14.17s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run stdgalleries` - exit 0

```
test galleries::the_fences_of_the_generic_library_are_checked ... ok
test galleries::a_dirty_gallery_is_reported_by_fence ... ok
test galleries::the_fences_generics_lifted_are_checked ... ok
test galleries::the_fences_composite_values_lifted_are_checked ... ok
test galleries::the_generic_module_fences_are_checked ... ok
test galleries::every_gallery_passes_check ... ok
test galleries::every_gallery_references_its_std_items ... ok
test galleries::no_gallery_has_an_unresolved_member ... ok
test galleries::every_gallery_builds_with_no_diagnostics ... ok
test galleries::the_gate_builds_20_fences ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 7.99s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
```

`Run msformat` - exit 0

```
test format::a_comment_on_its_own_line_stays_before_its_node ... ok
test format::a_statement_with_an_inner_comment_is_kept_as_written ... ok
test format::the_guard_refuses_a_text_that_lost_a_comment ... ok
test format::the_formatted_tree_equals_the_sources ... ok
test format::formatting_twice_changes_nothing ... ok
test format::formatting_keeps_the_printed_tree_of_every_shipped_source ... ok
test format::every_standard_library_file_is_in_the_formatters_form ... ok
test format::the_corpus_keeps_every_comment ... ok
test format::the_corpus_keeps_every_tree ... ok
test format::the_corpus_is_stable_under_a_second_format ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 96 filtered out; finished in 17.68s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run runerrors` - exit 0

```
running 5 tests
test run_errors::a_floating_node_from_source_is_e0503 ... ok
test run_errors::a_loop_of_two_voltage_sources_from_source_is_e0503 ... ok
test run_errors::a_nan_contribution_from_source_is_e0507 ... ok
test run_errors::a_division_by_zero_under_known_control_fails_the_run_with_e0105 ... ok
test run_errors::an_unwrap_of_none_under_known_control_fails_the_run_with_e0105 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 3.53s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/boundary/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/022cd56611a29f21/out/boundary-022cd56611a29f21)
```

`Run elabanalog` - exit 0

```
test analog::potential_and_flow_on_one_branch_is_e0415 ... ok
test analog::frequency_analysis_and_bound_step_lower ... ok
test analog::sites_are_numbered_in_source_order_and_named ... ok
test analog::the_device_bodies_equal_the_structural_goldens ... ok
test analog::two_analog_blocks_keep_their_locals_apart ... ok
test analog::value_code_lowers_to_the_same_forms_and_functions_once ... ok
test analog::a_branch_from_a_node_to_itself_is_e0241 ... ok
test analog::bound_step_under_an_if_is_p0001 ... ok
test analog::a_quantity_attribute_outside_the_three_is_e0204 ... ok
test analog::a_ddt_off_the_top_of_a_flow_contribution_is_refused ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 30 filtered out; finished in 1.78s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/elab_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2bc09a24bfc47a27/out/elab_analog-2bc09a24bfc47a27)
```

`Run typesstructure` - exit 0

```
test structure::instance_name_types_as_the_pub_item ... ok
test structure::feedback_through_an_unknown_of_a_module_is_accepted ... ok
test structure::a_commit_to_a_childs_carrier_is_e0222 ... ok
test structure::a_continuous_argument_read_by_a_callee_definition_is_e0336 ... ok
test structure::instance_name_of_an_item_that_is_not_pub_is_e0343 ... ok
test structure::a_discrete_argument_read_by_a_callee_definition_is_accepted ... ok
test structure::a_listed_attribute_on_the_wrong_item_is_e0904 ... ok
test structure::an_attribute_a1_does_not_list_is_e0904 ... ok
test structure::a_cycle_with_a_direct_dependence_at_every_result_is_e0353 ... ok
test structure::an_initial_value_that_reads_a_carrier_is_e0210 ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 58 filtered out; finished in 2.06s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run typescarriers` - exit 0

```
test carriers::an_initial_value_under_an_undelayed_definition_is_e0338 ... ok
test carriers::a_carried_type_without_repr_is_e0112 ... ok
test carriers::prev_is_typed_on_a_carrier ... ok
test carriers::two_definitions_of_one_carrier_are_e0335 ... ok
test carriers::a_continuous_expression_at_an_in_port_is_e0316 ... ok
test carriers::a_target_the_module_may_not_drive_is_e0222 ... ok
test carriers::an_out_port_takes_only_a_carrier_the_parent_hands_over ... ok
test carriers::a_carrier_of_another_value_type_is_e0251 ... ok
test carriers::an_initial_value_of_the_wrong_kind_is_e0210 ... ok
test carriers::a_continuous_definition_is_e0336 ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 60 filtered out; finished in 5.15s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/types_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d90e9defa63663f6/out/types_carriers-d90e9defa63663f6)
```

`Run typesresults` - exit 0

```
test results::a_continuous_result_read_where_probes_are_not_allowed_is_e0354 ... ok
test results::a_composite_param_of_a_module_with_a_result_checks_at_its_placement ... ok
test results::a_placement_has_its_result_type ... ok
test results::an_event_result_outside_an_event_position_is_e0354 ... ok
test results::trailing_option_inputs_may_be_left_out ... ok
test results::a_placement_in_a_const_context_is_e0352 ... ok
test results::a_let_that_reads_itself_is_e0332_or_e0353 ... ok
test results::a_module_with_a_result_is_typed ... ok
test results::an_analog_read_of_a_carrier_is_the_value ... ok
test results::now_and_analysis_static_are_typed ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 61 filtered out; finished in 3.50s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/types_modules/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/848233e966cfd0c2/out/types_modules-848233e966cfd0c2)
```

`Run hygiene` - exit 0

```
test suite_hygiene::root_targets_match_the_naming_rule ... ok
test suite_hygiene::the_walk_covers_the_three_solver_crates ... ok
test suite_hygiene::every_integration_target_declares_its_scope ... ok
test suite_hygiene::no_msl_file_uses_a_removed_form ... ok
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::no_disabled_test_code ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; finished in 2.23s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run bookcorestd` - exit 0

```
test core_std::the_probe_writes_a_check_and_a_log_record ... ok
test core_std::the_rc_module_of_the_carriers_part_runs ... ok
test core_std::a_crates_own_vt_replaces_the_library_one ... ok
test core_std::the_probes_have_the_short_names_the_nature_gives ... ok
test core_std::the_pad_drives_its_node_and_reads_it_back ... ok
test core_std::the_watchdog_builds_with_its_u16_param ... ok
test core_std::the_tour_module_runs_its_analog_and_digital_blocks ... ok
test core_std::the_watchdog_ends_the_run_at_the_fourth_edge_with_the_button_held ... ok
test core_std::the_resolved_line_runs_on_its_nature ... ok
test core_std::the_register_with_a_setup_check_runs ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 337 filtered out; finished in 10.20s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookinventory` - exit 0

```
test inventory_guard::the_gaps_guard_names_a_missing_and_an_extra_row ... ok
test inventory_guard::no_row_diverges ... ok
test inventory_guard::the_owner_and_disputed_rules_name_what_they_break ... ok
test inventory_guard::the_guard_names_a_block_without_a_row_and_a_row_naming_no_test ... ok
test inventory_guard::a_model_across_blocks_names_one_test ... ok
test inventory_guard::every_block_of_the_book_has_one_row ... ok
test inventory_guard::run_rows_name_tests_that_run_their_model ... ok
test inventory_guard::every_row_names_an_existing_test ... ok
test inventory_guard::the_book_reads_every_block ... ok
test inventory_guard::the_book_uses_no_removed_name ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 0.12s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run irchecks` - exit 0

```
test check::a_top_alone_prints_and_checks ... ok
test check::a_table_expression_is_built_checked_and_printed ... ok
test check::a_recursive_call_or_an_unbound_local_is_named ... ok
test check::a_cyclic_expression_is_named_without_hanging ... ok
test check::a_duplicated_path_is_named ... ok
test check::an_instance_with_wrong_arity_is_named ... ok
test check::a_wrong_type_in_an_analog_position_is_named ... ok
test check::an_out_of_range_id_is_named ... ok
test check::a_misplaced_or_duplicated_site_is_named ... ok
test check::a_built_ir_checks_clean ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 139 filtered out; finished in 0.06s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run bookpackages` - exit 0

```
test packages::a_crate_reaches_another_only_through_its_manifest ... ok
test packages::e0401_a_behavior_block_lives_in_the_file_of_its_module ... ok
test packages::e0610_is_raised_for_include_str_in_a_module ... ok
test packages::e0162_one_name_in_one_namespace_is_declared_once ... ok
test packages::e0161_a_private_item_and_a_module_file_that_is_not_there_or_is_there_twice ... ok
test packages::a_function_named_like_a_dependency_does_not_clash_with_it ... ok
test packages::the_crate_root_of_the_bigger_project_loads_its_files_and_reaches_its_dependency ... ok
test packages::a_local_namespace_and_a_dependency_of_one_name_make_the_use_ambiguous ... ok
test packages::the_lowpass_project_runs_as_the_book_assembles_it ... ok
test packages::the_include_str_table_runs ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 346 filtered out; finished in 3.57s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookcheatsheet_cheat_sheet` - exit 0

```
test cheat_sheet::an_array_of_bits_with_no_initial_value_is_e0187 ... ok
test cheat_sheet::the_module_card_runs_with_its_value_input_and_its_out_carrier ... ok
test cheat_sheet::the_analog_card_runs ... ok
test cheat_sheet::the_body_items_card_runs_with_its_generation ... ok
test cheat_sheet::the_template_card_runs ... ok
test cheat_sheet::the_module_card_runs_for_its_const_generic_without_its_value_input ... ok
test cheat_sheet::the_digital_card_runs ... ok
test cheat_sheet::the_debug_prints_card_runs_with_its_analog_trace ... ok
test cheat_sheet::the_files_card_runs ... ok
test cheat_sheet::a_name_of_yours_hides_the_library_but_not_the_core ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 347 filtered out; finished in 7.04s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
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
