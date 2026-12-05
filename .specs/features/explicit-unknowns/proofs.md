# explicit-unknowns proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 95 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run src / test a_binary_carrier_of_any_shape_is_read_as_its_value_everywhere ... ok` | pass |
| C2 | `run src / test control_on_a_carrier_runs_one_path ... ok` | pass |
| C3 | `run src / test the_buck_elaborated_from_source_holds_no_flag_and_no_merge ... ok` | pass |
| C4 | `run types / test unknown_is_a_name_that_does_not_resolve ... ok` | pass |
| C5 | `run types / test the_flag_methods_do_not_resolve ... ok` | pass |
| C6 | `run src / test maybe_is_an_ordinary_field_of_a_record ... ok` | pass |
| C7 | `run hygiene / test retired_unknown_codes_are_raised_nowhere ... ok` | pass |
| C8 | `run ops / test control_refuses_a_logic_and_an_option ... ok` | pass |
| C9 | `run logic / test analog_reads_a_logic_through_a_function ... ok` | pass |
| C10 | `run ops / test analog_refuses_a_bare_logic ... ok` | pass |
| C11 | `run src / test a_written_initial_value_is_the_value_at_the_start ... ok` | pass |
| C12 | `run src / test a_carrier_without_a_value_starts_at_its_default ... ok` | pass |
| C13 | `run src / test an_element_never_committed_reads_its_initial_value ... ok` | pass |
| C14 | `run types / test a_missing_initial_value_is_e0187_naming_the_carrier ... ok` | pass |
| C15 | `run types / test an_undriven_carrier_without_default_is_e0187 ... ok` | pass |
| C16 | `run session / test an_undriven_top_port_without_default_refuses_the_analysis ... ok` | pass |
| C17 | `run types / test the_types_that_have_a_default ... ok` | pass |
| C18 | `run types / test deriving_default_over_a_number_is_e0187 ... ok` | pass |
| C19 | `run types / test no_primitive_numeric_type_has_a_default ... ok` | pass |
| C20 | `run src / test an_unbound_option_param_is_none ... ok` | pass |
| C21 | `run src / test an_option_carrier_is_read_by_matching ... ok` | pass |
| C22 | `run logic / test an_option_of_logic_is_none_or_a_whole_vector ... ok` | pass |
| C23 | `run ops / test logic_is_compiled_from_the_library_source ... ok` | pass |
| C24 | `run logic / test logic_lays_out_two_planes ... ok` | pass |
| C25 | `run logic / test logic_reads_a_four_state_pattern ... ok` | pass |
| C26 | `run logic / test at_gives_the_state_of_one_level ... ok` | pass |
| C27 | `run logic / test and_follows_the_four_state_table ... ok` | pass |
| C28 | `run logic / test or_follows_the_four_state_table ... ok` | pass |
| C29 | `run logic / test xor_follows_the_four_state_table ... ok` | pass |
| C30 | `run logic / test not_follows_the_four_state_table ... ok` | pass |
| C31 | `run logic / test shifts_move_states_and_fill_with_zero ... ok` | pass |
| C32 | `run logic / test a_logic_and_a_binary_value_combine_level_by_level ... ok` | pass |
| C33 | `run ops / test arithmetic_and_ordering_refuse_a_logic ... ok` | pass |
| C34 | `run logic / test equality_of_logic_is_a_logic ... ok` | pass |
| C35 | `run logic / test same_compares_the_four_states ... ok` | pass |
| C36 | `run logic / test the_four_tests_of_a_logic ... ok` | pass |
| C37 | `run ops / test deriving_partial_eq_over_a_logic_is_e0187 ... ok` | pass |
| C38 | `run logic / test a_binary_value_converts_to_logic ... ok` | pass |
| C39 | `run logic / test a_logic_converts_to_an_option_of_bits ... ok` | pass |
| C40 | `run logic / test to_volts_gives_the_level_of_each_state ... ok` | pass |
| C41 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C42 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C43 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C44 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C45 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C46 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C47 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C48 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C49 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C50 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C51 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C52 | `run src / test a_change_is_a_different_value ... ok` | pass |
| C53 | `run src / test the_first_commit_is_a_change ... ok` | pass |
| C54 | `run src / test prev_is_the_initial_value_before_a_change ... ok` | pass |
| C55 | `run src / test an_edge_is_a_transition ... ok` | pass |
| C56 | `run src / test a_carrier_that_starts_high_has_not_risen ... ok` | pass |
| C57 | `run src / test settle_runs_as_before ... ok` | pass |
| C58 | `run src / test an_event_read_is_a_bool ... ok` | pass |
| C59 | `run src / test a_false_guard_runs_nothing ... ok` | pass |
| C60 | `run records / test a_record_holds_its_declared_fields_only ... ok` | pass |
| C61 | `run records / test a_require_is_a_pass_or_a_fail ... ok` | pass |
| C62 | `run records / test a_fatal_record_ends_the_run ... ok` | pass |
| C63 | `run clirun / test a_logic_cell_prints_its_pattern ... ok` | pass |
| C64 | `run clirun / test an_option_cell_prints_none_or_the_value ... ok` | pass |
| C65 | `run cache / test an_entry_of_the_earlier_contract_is_rebuilt ... ok` | pass |
| C66 | `run abi / test the_shipped_layouts_hold_the_value_only ... ok` | pass |
| C67 | `run abicontract / test the_host_has_one_commit ... ok` | pass |
| C68 | `run plan / test an_option_carrier_pin_is_presence_then_payload ... ok` | pass |
| C69 | `run logic / test the_plan_lays_a_logic_pin_as_two_planes ... ok` | pass |
| C70 | `run relax / test a_drive_pin_ends_with_a_plain_driving_byte ... ok` | pass |
| C71 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C72 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C73 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C74 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C75 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C76 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C77 | `run bookvalues / test the_values_chapter_teaches_the_explicit_model ... ok` | pass |
| C78 | `run booklang / test the_book_says_numbers_have_no_default ... ok` | pass |
| C79 | `run bookinv / test the_book_uses_no_removed_name ... ok` | pass |
| C80 | `run booknatures / test the_book_drives_nets_with_strength ... ok` | pass |
| C81 | `run bookinv / test every_listing_that_does_not_run_names_its_gap ... ok` | pass |
| C82 | `run bookabi / test the_abi_chapter_describes_the_unreleased_contract ... ok` | pass |
| C83 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C84 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C85 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C86 | `run hygiene / test no_source_uses_a_removed_unknown_form ... ok` | pass |
| C87 | `run hygiene / test every_unknown_test_has_a_successor ... ok` | pass |
| C88 | `run excerpts / test excerpts::every_part_seven_fence_is_in_its_file ... ok` | pass |
| C89 | `run twins / test every_twin_prints_the_bytes_it_printed_before_the_move ... ok` | pass |
| C90 | `run buckcli / test piperine_test_passes_on_the_buck ... ok` | pass |
| C91 | `run integrated / test the_runs_execute_at_once_in_their_own_build_directories ... ok` | pass |
| C91 | `run cliintegrated / test piperine_test_passes_pi_loop_and_threshold ... ok` | pass |
| C92 | `run types / test a_definition_or_a_child_out_port_specifies_the_value ... ok` | pass |
| Build | `cargo build -p piperine-abi -p piperine-digital-solver -p piperine-analog-solver -p piperine-solver -p piperin` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |

## Output

`Run src` - exit 0

```
test explicit::an_option_carrier_is_read_by_matching ... ok
test explicit::maybe_is_an_ordinary_field_of_a_record ... ok
test explicit::an_edge_is_a_transition ... ok
test explicit::prev_is_the_initial_value_before_a_change ... ok
test explicit::the_buck_elaborated_from_source_holds_no_flag_and_no_merge ... ok
test explicit::settle_runs_as_before ... ok
test explicit::control_on_a_carrier_runs_one_path ... ok
test explicit::short_circuit_operands_decide_as_bools ... ok
test explicit::the_first_commit_is_a_change ... ok
test explicit::a_carrier_that_starts_high_has_not_risen ... ok

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 89 filtered out; finished in 25.53s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/source_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/ba73699157965daf/out/source_values-ba73699157965daf)
```

`Run types` - exit 0

```
test explicit::no_primitive_numeric_type_has_a_default ... ok
test explicit::the_types_that_have_a_default ... ok
test explicit::an_undriven_carrier_without_default_is_e0187 ... ok
test explicit::width_is_typed_u32_on_a_concrete_type ... ok
test explicit::logic_and_matches_bits_are_typed_over_logic ... ok
test explicit::a_definition_or_a_child_out_port_specifies_the_value ... ok
test explicit::a_function_that_reads_its_parameter_takes_a_carrier_in_analog ... ok
test explicit::unknown_is_a_name_that_does_not_resolve ... ok
test explicit::a_missing_initial_value_is_e0187_naming_the_carrier ... ok
test explicit::the_flag_methods_do_not_resolve ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 72 filtered out; finished in 2.86s

    Finished `test` profile [unoptimized] target(s) in 0.20s
     Running tests/types_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/e54f3167f144e5d2/out/types_values-e54f3167f144e5d2)
```

`Run hygiene` - exit 0

```
test suite_hygiene::no_msl_file_uses_a_removed_form ... ok
test suite_hygiene::root_targets_match_the_naming_rule ... ok
test suite_hygiene::every_integration_target_declares_its_scope ... ok
test suite_hygiene::the_walk_covers_the_three_solver_crates ... ok
test suite_hygiene::every_ignored_doc_example_is_registered ... ok
test suite_hygiene::no_ignored_tests ... ok
test suite_hygiene::no_file_scope_lint_suppression ... ok
test suite_hygiene::no_disabled_test_code ... ok
test suite_hygiene::retired_unknown_codes_are_raised_nowhere ... ok
test suite_hygiene::every_unknown_test_has_a_successor ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 10 filtered out; finished in 2.58s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/suite/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/eb794a6cccd908e9/out/suite-eb794a6cccd908e9)
```

`Run ops` - exit 0

```
test operators::two_impls_for_one_type_and_one_right_operand_are_e0187 ... ok
test operators::the_right_operand_picks_the_impl ... ok
test operators::an_operator_without_an_impl_is_e0180 ... ok
test operators::an_associated_call_that_gives_no_const_argument_is_e0181_naming_its_function ... ok
test operators::deriving_partial_eq_over_a_logic_is_e0187 ... ok
test operators::an_operator_on_a_struct_is_its_impl_function_and_takes_its_out ... ok
test operators::analog_refuses_a_bare_logic ... ok
test operators::control_refuses_a_logic_and_an_option ... ok
test operators::logic_is_compiled_from_the_library_source ... ok
test operators::arithmetic_and_ordering_refuse_a_logic ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 78 filtered out; finished in 3.03s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/types_values/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/e54f3167f144e5d2/out/types_values-e54f3167f144e5d2)
```

`Run logic` - exit 0

```
test logic::logic_and_matches_bits_give_the_table_values ... ok
test logic::logic_lays_out_two_planes ... ok
test logic::not_follows_the_four_state_table ... ok
test logic::the_tables_hold_at_sixty_four_levels ... ok
test logic::same_compares_the_four_states ... ok
test logic::or_follows_the_four_state_table ... ok
test logic::shifts_move_states_and_fill_with_zero ... ok
test logic::logic_reads_a_four_state_pattern ... ok
test logic::the_four_tests_of_a_logic ... ok
test logic::xor_follows_the_four_state_table ... ok

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 30 filtered out; finished in 20.71s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/source_stdlib/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/5d108c490ac032d6/out/source_stdlib-5d108c490ac032d6)
```

`Run session` - exit 0

```
test session::an_undriven_top_port_without_default_refuses_the_analysis ... ok
test session::a_structural_enum_passed_through_a_wrapper_selects_the_variant ... ok
test session::a_structural_params_text_selects_its_variant ... ok
test session::a_top_with_discrete_in_ports_starts_them_at_their_initial_values ... ok
test session::an_enum_param_set_by_variant_name ... ok
test session::an_unknown_variant_is_e0802_listing_the_variants ... ok
test session::an_integer_above_2_pow_53_is_set_exactly ... ok
test session::params_passed_through_a_wrappers_placement_run ... ok
test session::a_structural_param_overrides_before_the_run_and_is_refused_during_it ... ok
test session::a_structural_params_bad_text_is_e0802 ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 59.32s

    Finished `test` profile [unoptimized] target(s) in 0.14s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.87s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run records` - exit 0

```
test records::a_record_holds_its_declared_fields_only ... ok
test records::a_stream_named_like_a_signal_of_the_same_record_size_keeps_the_signals_changes ... ok
test records::a_text_field_is_the_sources_literal ... ok
test records::an_emit_gives_one_record_with_time_instance_stream_and_fields ... ok
test records::a_failed_require_is_one_checks_record_with_pass_false ... ok
test records::a_fatal_record_ends_the_run ... ok
test records::a_run_ended_by_finish_gives_its_rows_to_the_instant ... ok
test records::a_require_is_a_pass_or_a_fail ... ok
test records::records_arrive_in_time_order ... ok
test records::keep_matches_a_stream_name_or_its_full_path ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 11 filtered out; finished in 16.34s

    Finished `test` profile [unoptimized] target(s) in 0.30s
     Running tests/records/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/63d2c8e8c034f3fa/out/records-63d2c8e8c034f3fa)
```

`Run clirun` - exit 0

```
test run::an_option_cell_prints_none_or_the_value ... ok
test run::a_fatal_run_prints_its_message_and_exits_1 ... ok
test run::the_project_flag_uses_that_directory_and_never_searches ... ok
test run::run_of_a_top_with_a_node_port_is_e0810 ... ok
test run::records_stay_when_the_analysis_fails ... ok
test run::an_array_of_carriers_prints_by_element_and_whole_in_every_format ... ok
test run::run_prints_the_fatal_line_and_exits_1 ... ok
test run::number_widths_print_exactly_in_every_format ... ok
test run::param_of_an_integer_from_the_command_line_reads_from_the_start ... ok
test run::stdout_is_the_same_from_two_caches_and_two_directories ... ok

test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 18.37s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```

`Run cache` - exit 0

```
running 6 tests
test cache::a_directory_is_created_private ... ok
test cache::the_key_changes_with_any_part ... ok
test cache::an_unwritable_directory_is_named ... ok
test cache::concurrent_opens_of_one_directory_both_succeed ... ok
test cache::an_entry_of_the_earlier_contract_is_rebuilt ... ok
test cache::two_racing_builds_leave_one_entry_and_no_staging ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 32 filtered out; finished in 4.93s

    Finished `test` profile [unoptimized] target(s) in 0.27s
     Running tests/compile/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/05a58833a8d40a9c/out/compile-05a58833a8d40a9c)
```

`Run abi` - exit 0

```
running 4 tests
test layouts::an_option_pin_is_presence_then_payload ... ok
test layouts::a_logic_pin_is_two_planes ... ok
test layouts::the_shipped_layouts_hold_the_value_only ... ok
test layouts::layout_equality_ignores_names ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/contract/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/807da4ad602b0f28/out/contract-807da4ad602b0f28)
```

`Run abicontract` - exit 0

```
running 8 tests
test contract::a_list_whose_stride_is_below_its_element_is_refused ... ok
test contract::crate_declares_no_dependency ... ok
test contract::empty_list_yields_nothing ... ok
test contract::every_constant_has_its_pinned_value ... ok
test contract::list_reads_by_the_producers_stride ... ok
test contract::the_host_has_one_commit ... ok
test contract::no_unsafe_outside_raw_thunk_and_caller ... ok
test contract::raw_views_have_no_public_pointer_field ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 15 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/contract/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-abi/807da4ad602b0f28/out/contract-807da4ad602b0f28)
```

`Run plan` - exit 0

```
test digital_shape::an_option_carrier_pin_is_presence_then_payload ... ok
test digital_shape::every_record_layout_holds_its_declared_fields_only ... ok
test digital_shape::the_drive_layout_appends_a_plain_driving_byte ... ok
test digital_shape::an_if_lists_its_then_statement_before_its_else ... ok
test digital_shape::an_event_is_an_event_pin_and_its_function ... ok
test digital_shape::only_a_literal_positive_delay_is_later ... ok
test digital_shape::a_drive_is_a_discrete_function ... ok
test digital_shape::a_reaction_lists_its_events_reads_and_statements ... ok
test digital_shape::carriers_are_discrete_pins_that_hold_the_value_only ... ok
test digital_shape::every_buck_slice_shape_validates ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/shape/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/51d8e75802b97161/out/shape-51d8e75802b97161)
```

`Run relax` - exit 0

```
running 5 tests
test relax::an_unsettled_loop_is_e0511_naming_its_drives ... ok
test relax::a_relaxing_cycle_starts_absent_and_stops_within_drives_plus_one_passes ... ok
test relax::a_released_loop_keeps_no_earlier_level ... ok
test relax::an_absent_drive_is_left_out_and_a_present_one_is_passed_whatever_its_value ... ok
test relax::a_drive_pin_ends_with_a_plain_driving_byte ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 113 filtered out; finished in 0.00s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run bookvalues` - exit 0

```
test values::e0601_an_emit_in_a_module_body_is_misplaced_output ... ok
test values::a_message_with_values_is_a_record_with_a_text_field ... ok
test values::a_function_has_the_class_its_body_gives ... ok
test values::after_schedules_the_new_value_a_delay_later_and_each_toggle_fires_the_reaction_again ... ok
test values::analog_reads_a_digital_carrier_directly ... ok
test values::e0187_a_signal_with_no_first_value_and_no_default_is_refused ... ok
test values::blinky_counts_three_rising_edges_in_three_microseconds ... ok
test values::an_undriven_top_level_in_port_with_no_default_is_refused ... ok
test values::a_param_has_a_default_a_check_and_a_binding_but_no_assignment ... ok
test values::the_monitor_file_runs_its_window_monitor_its_adder_and_its_logic_peek ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 341 filtered out; finished in 10.23s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run booklang` - exit 0

```
test language::the_sum_below_listing_runs_with_the_literal_typed_by_its_use ... ok
test language::e0909_e0905_and_e0903_a_literal_too_large_a_character_and_a_keyword_as_a_name ... ok
test language::the_prelude_gives_its_constants ... ok
test language::e0903_mut_is_not_a_word_of_the_language ... ok
test language::the_literal_forms_have_the_values_their_comments_give ... ok
test language::blocks_ifs_and_matches_are_expressions_with_one_value ... ok
test language::constants_and_functions_compute_before_and_during_the_run ... ok
test language::a_fault_ends_the_analysis_or_the_build_and_a_non_finite_value_ends_the_solve ... ok
test language::arithmetic_keeps_the_low_bits_and_as_converts_without_failing ... ok
test language::floats_of_every_width_and_wide_integers_run ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 345 filtered out; finished in 10.45s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookinv` - exit 0

```
test inventory_guard::the_gaps_guard_names_a_missing_and_an_extra_row ... ok
test inventory_guard::the_owner_and_disputed_rules_name_what_they_break ... ok
test inventory_guard::refused_rows_name_tests_that_expect_their_refusal ... ok
test inventory_guard::the_guard_names_a_block_without_a_row_and_a_row_naming_no_test ... ok
test inventory_guard::every_block_of_the_book_has_one_row ... ok
test inventory_guard::disputed_rows_are_listed_for_the_user ... ok
test inventory_guard::run_rows_name_tests_that_run_their_model ... ok
test inventory_guard::every_row_names_an_existing_test ... ok
test inventory_guard::the_book_reads_every_block ... ok
test inventory_guard::the_book_uses_no_removed_name ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 0.14s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run booknatures` - exit 0

```
test natures::e0310_a_one_driver_port_needs_a_direction ... ok
test natures::the_book_shows_the_natures_the_standard_library_gives ... ok
test natures::behavior_crosses_freely_inside_one_module ... ok
test natures::a_resistor_that_heats_itself_finds_the_temperature_where_power_in_equals_power_out ... ok
test natures::an_out_port_gives_the_initial_value ... ok
test natures::a_module_reaches_other_nodes_only_through_its_ports_and_gnd_is_everywhere ... ok
test natures::the_pulldown_alarm_prints_the_exercise_answer ... ok
test natures::the_stream_bundle_and_its_slice_run ... ok
test natures::the_alarm_prints_three_records_of_the_line ... ok
test natures::signals_of_every_family_run ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 339 filtered out; finished in 7.93s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookabi` - exit 0

```
running 3 tests
test abi::the_abi_chapter_describes_the_unreleased_contract ... ok
test abi::two_resistors_of_one_shape_divide_a_source_by_their_values ... ok
test abi::the_flip_flop_starts_low_and_takes_its_input_at_the_rising_edge ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 355 filtered out; finished in 2.08s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run excerpts` - exit 0

```
test excerpts::a_missing_fence_is_named ... ok
test excerpts::the_forward_guard_covers_part_seven ... ok
test excerpts::every_part_seven_fence_is_in_its_file ... ok
test excerpts::the_reverse_guard_counts_only_valid_fences_by_whole_line ... ok
test excerpts::a_missing_item_is_named ... ok
test excerpts::prelude_items_outside_part_seven_are_shown_pub ... ok
test excerpts::every_std_behavior_block_is_in_a_fence ... ok
test excerpts::the_reverse_guard_covers_std ... ok
test excerpts::every_std_item_is_in_a_fence ... ok
test excerpts::the_ahead_lists_hold_only_what_still_differs ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 59 filtered out; finished in 0.26s

    Finished `test` profile [unoptimized] target(s) in 0.13s
     Running tests/std/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9622a44f275d9fbd/out/std-9622a44f275d9fbd)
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

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 24.17s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/twins.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/35b634ab1e585d21/out/twins-35b634ab1e585d21)
```

`Run buckcli` - exit 0

```
running 8 tests
test the_buck_has_its_bench_and_two_runs ... ok
test idle_keeps_the_mode_off ... ok
test the_buck_runs_print_at_most_16_lines ... ok
test startup_ends_with_the_reference_at_128 ... ok
test startup_ends_within_3_millivolts_of_0_8_volts ... ok
test startup_prints_the_whole_start_on_its_grid ... ok
test piperine_test_passes_on_the_buck ... ok
test startup_prints_no_failed_check ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 45.29s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/buck.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/1d93f3f99a4995bc/out/buck-1d93f3f99a4995bc)
```

`Run integrated` - exit 0

```
test state_machine::two_edges_with_over_voltage_enter_fault_with_the_dump_switch_on ... ok
test threshold::the_edges_stream_holds_eight_alternating_records ... ok
test state_machine::the_enums_print_as_their_variant_indices ... ok
test threshold::the_counters_read_four_rises_and_four_falls ... ok
test threshold::the_capacitor_follows_its_closed_form ... ok
test suite::a_failed_run_panics_every_asker_with_its_message_and_an_unknown_run_is_named ... ok
test sample_hold::the_hold_node_tracks_the_source ... ok
test sample_hold::the_done_strobe_is_exactly_50_nanoseconds_wide ... ok
test package::opening_every_run_leaves_only_the_package_sources ... ok
test package::every_run_compiles_with_no_warning_and_valid_shapes ... ok

test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 25.04s

    Finished `test` profile [unoptimized] target(s) in 0.35s
     Running tests/integrated/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/705a1982bd4c7584/out/integrated-705a1982bd4c7584)
```

`Run cliintegrated` - exit 0

```
running 3 tests
test integrated::pi_loop_prints_its_run_line_and_10001_rows_ending_near_128 ... ok
test integrated::piperine_test_passes_pi_loop_and_threshold ... ok
test integrated::pi_loop_prints_no_failed_check_and_records_every_passing_one ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 103 filtered out; finished in 7.42s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/commands/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/60593dd0dc3615a3/out/commands-60593dd0dc3615a3)
```
