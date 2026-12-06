# resolved-nets proofs

**HEAD**: 6bbaa4470
**Tree**: clean
**Shell**: /bin/sh
**Result**: 98 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run sourcenatures / test a_counter_over_a_project_byte_nature_commits_and_records ... ok` | pass |
| C2 | `run sourcenatures / test a_project_nature_carrier_connects_to_a_port_of_the_same_nature ... ok` | pass |
| C3 | `run typesnatures / test a_project_discrete_port_without_a_direction_is_e0310 ... ok` | pass |
| C4 | `run typesnatures / test connecting_byte_to_bit_u8_is_e0251_naming_both_natures ... ok` | pass |
| C5 | `run typesnatures / test a_nature_value_without_repr_is_e0112 ... ok` | pass |
| C6 | `run typesnatures / test a_second_driver_of_a_project_discrete_carrier_is_e0220 ... ok` | pass |
| C7 | `run typesnatures / test a_generic_project_nature_takes_its_argument_or_its_default ... ok` | pass |
| C8 | `run typesnatures / test an_impl_resolve_makes_a_discrete_nature_resolved ... ok` | pass |
| C9 | `run typesnatures / test resolve_may_call_a_library_or_project_function ... ok` | pass |
| C10 | `run typesnatures / test an_impl_resolve_of_another_shape_is_e0203 ... ok` | pass |
| C11 | `run typesnatures / test a_resolve_field_is_not_a_nature_field ... ok` | pass |
| C12 | `run typesnatures / test a_direction_on_a_resolved_port_is_e0310 ... ok` | pass |
| C13 | `run sourceresolved / test an_initial_value_is_the_declaring_modules_first_drive ... ok` | pass |
| C14 | `run elabnatures / test resolve_is_instantiated_once_per_drive_count ... ok` | pass |
| C15 | `run sourceresolved / test three_summing_drivers_give_their_sum_in_the_microstep_any_changes ... ok` | pass |
| C16 | `run sourceresolved / test an_undriven_resolved_carrier_holds_resolve_of_no_drive ... ok` | pass |
| C17 | `run sourceresolved / test resolve_receives_the_drives_in_instance_path_order ... ok` | pass |
| C18 | `run sourceresolved / test a_drive_without_initial_value_is_its_types_default_until_its_first_commit ... ok` | pass |
| C19 | `run sourceresolved / test a_drive_change_that_leaves_the_value_fires_no_changed ... ok` | pass |
| C20 | `run typesnatures / test a_definition_and_a_commit_of_one_resolved_carrier_is_e0221 ... ok` | pass |
| C21 | `run sourceresolved / test others_is_resolve_of_every_drive_but_the_readers ... ok` | pass |
| C22 | `run sourceresolved / test others_of_a_module_without_a_drive_is_the_value ... ok` | pass |
| C23 | `run typesnatures / test others_on_a_one_driver_carrier_is_e0224 ... ok` | pass |
| C24 | `run elabnatures / test others_depends_on_the_other_drives_only ... ok` | pass |
| C25 | `run sourceresolved / test a_loop_of_resolved_drives_is_accepted_and_settles ... ok` | pass |
| C26 | `run relax / test a_relaxing_cycle_starts_absent_and_stops_within_drives_plus_one_passes ... ok` | pass |
| C27 | `run sourcenets / test two_parallel_trans_carry_a_strong_level_and_stay_two_carriers ... ok` | pass |
| C28 | `run sourceresolved / test a_loop_that_does_not_settle_stops_the_run_with_e0511_naming_its_drives ... ok` | pass |
| C29 | `run elabnatures / test a_loop_through_a_one_driver_carrier_across_instances_is_e0339 ... ok` | pass |
| C30 | `run relax / test a_released_loop_keeps_no_earlier_level ... ok` | pass |
| C31 | `run relax / test relax::an_absent_drive_is_left_out_and_a_present_one_is_passed_whatever_its_value ... ok` | pass |
| C32 | `run sourcenets / test strongest_gives_the_table_of_22_3_2 ... ok` | pass |
| C33 | `run sourcenets / test strongest_of_equal_drives_is_that_drive_in_any_order ... ok` | pass |
| C34 | `run sourcenets / test a_typed_bus_resolves_to_free_byte_or_contended ... ok` | pass |
| C35 | `run sourcenets / test tribuf_drives_strong_or_high_impedance ... ok` | pass |
| C36 | `run sourcenets / test a_pull_wins_only_while_every_stronger_drive_is_released ... ok` | pass |
| C37 | `run sourcenets / test nets::a_keeper_drives_weak_unknown_until_it_sees_a_level_then_holds_it ... ok` | pass |
| C38 | `run sourcenets / test tran_drives_each_side_with_the_others_of_the_other ... ok` | pass |
| C39 | `run sourcenets / test nets::tgate_joins_while_select_high_or_select_complement_low ... ok` | pass |
| C40 | `run sourceresolved / test resolved_nets_run_at_the_microsteps_of_each_sweep_point_and_hold_in_ac ... ok` | pass |
| C41 | `run sourcenets / test bidir_drives_the_node_while_the_wire_is_driven ... ok` | pass |
| C42 | `run sourcenets / test bidir_drives_the_wire_from_the_node_when_released ... ok` | pass |
| C43 | `run sourcenets / test bidir_acts_as_driven_on_a_contended_net ... ok` | pass |
| C44 | `run sourcenets / test a_change_of_driving_is_a_time_point_and_a_jump ... ok` | pass |
| C45 | `run sourcenets / test nets::two_bidirectionals_alone_stop_the_run_with_e0511 ... ok` | pass |
| C46 | `run sourcenatures / test a_signal_flow_node_with_one_driver_solves_and_loads_nothing ... ok` | pass |
| C47 | `run sourcenatures / test a_gain_chain_over_vsignal_gives_the_product_of_the_gains ... ok` | pass |
| C48 | `run elabnatures / test a_signal_flow_node_with_no_or_two_drivers_is_e0242 ... ok` | pass |
| C49 | `run typesnatures / test a_flow_contribution_to_a_signal_flow_node_is_e0413 ... ok` | pass |
| C50 | `run sourcenatures / test vsignal_connected_to_an_electrical_port_is_conservative ... ok` | pass |
| C51 | `run typesnatures / test a_flow_probe_of_a_signal_flow_node_is_e0206 ... ok` | pass |
| C52 | `run booknatures / test the_alarm_prints_three_records_of_the_line ... ok` | pass |
| C53 | `run clibook / test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok` | pass |
| C54 | `run booknatures / test the_pulldown_alarm_prints_the_exercise_answer ... ok` | pass |
| C55 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C56 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C57 | `run speccodes / test no_owned_code_is_raised ... ok` | pass |
| C58 | `run irresolved / test a_resolved_net_is_built_checked_and_printed ... ok` | pass |
| C59 | `run interp / test resolved_forms_are_refused_by_name ... ok` | pass |
| C60 | `run planshape / test a_resolved_carrier_has_value_drive_and_others_pins ... ok` | pass |
| C61 | `run transresolve / test resolve_calls_the_instance_of_the_present_count ... ok` | pass |
| C62 | `run prototran / test an_unsettled_loop_is_e0511_naming_its_drives ... ok` | pass |
| C63 | `run elabnatures / test a_resolved_drive_without_default_or_initial_value_is_e0187 ... ok` | pass |
| C64 | `run bookmodules / test the_pi_controller_runs_with_its_generic_idt ... ok` | pass |
| C65 | `run bookdigital / test the_irq_line_runs_on_its_resolved_nature ... ok` | pass |
| C66 | `run bookcorestd / test the_resolved_line_runs_on_its_nature ... ok` | pass |
| C67 | `run bookinventory / test refused_rows_and_gaps_section_11_agree ... ok` | pass |
| C68 | `run sourcenatures / test an_undriven_top_signal_flow_port_is_driven_by_the_host_or_refused_at_the_run ... ok` | pass |
| C69 | `run typesnatures / test a_second_drive_of_a_one_driver_carrier_names_the_nature_and_resolve ... ok` | pass |
| C70 | `run sourcenets / test a_nature_with_two_impls_resolves_each_carrier_by_its_driven_type ... ok` | pass |
| C71 | `run typesnatures / test a_drive_no_impl_accepts_is_e0180_and_an_ambiguous_literal_e0181 ... ok` | pass |
| C72 | `run elabnatures / test two_driven_types_on_one_net_are_e0225 ... ok` | pass |
| C73 | `run sourcenets / test one_drive_still_goes_through_resolve ... ok` | pass |
| C74 | `run typesnatures / test a_library_module_on_a_nature_without_resolve_driven_is_e0187 ... ok` | pass |
| C75 | `run booknatures / test the_book_no_longer_says_the_alarm_is_refused ... ok` | pass |
| C76 | `run bookdigital / test digital::the_four_worked_nets_give_the_tables_of_function_4 ... ok` | pass |
| C77 | `run booknatures / test signals_of_every_family_run ... ok` | pass |
| C78 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C79 | `run typesgenmod / test a_nature_parameter_bound_by_resolve_is_a_resolved_carrier_in_the_body ... ok` | pass |
| C80 | `run typesgenmod / test a_placement_on_a_nature_without_the_resolve_impl_is_e0187_naming_nature_and_bound ... o` | pass |
| C81 | `run sourcenets / test a_tribuf_over_a_nature_parameter_runs_on_a_declared_nature ... ok` | pass |
| C82 | `run typesnatures / test an_impure_resolve_is_e0203_naming_its_class ... ok` | pass |
| C83 | `run typesaggregates / test a_param_of_the_librarys_logic_type_checks ... ok` | pass |
| C84 | `run sourcelogic / test a_logic_param_binds_a_pattern_and_a_reaction_reads_it ... ok` | pass |
| C85 | `run hostpatterns / test a_logic_param_is_set_by_its_pattern ... ok` | pass |
| C86 | `run hostpatterns / test the_host_drives_a_four_state_in_port ... ok` | pass |
| C87 | `run hostpatterns / test a_bad_character_and_a_wrong_length_are_e0702 ... ok` | pass |
| C88 | `run sourcenets / test two_carriers_of_one_instance_on_one_net_hold_two_drives ... ok` | pass |
| C89 | `run sourcenets / test a_tran_with_both_sides_on_one_net_settles_on_the_level ... ok` | pass |
| C90 | `run sourcenets / test a_match_over_options_and_a_resolve_walking_option_drives_run ... ok` | pass |
| C91 | `run irresolved / test a_resolved_signal_is_no_port_of_a_child_binding ... ok` | pass |
| C92 | `run hostpatterns / test a_logic_param_of_any_width_is_set_exactly_by_its_pattern ... ok` | pass |
| C93 | `run hostpatterns / test a_logic_param_of_any_width_is_set_exactly_by_its_leaves ... ok` | pass |
| C94 | `run irresolved / test a_resolution_whose_holders_do_not_fit_its_drives_is_refused ... ok` | pass |
| C95 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C96 | `run elabgenmod / test a_resolved_nature_parameter_lowers_to_a_resolved_carrier_of_the_instance_nature ... ok` | pass |
| Build | `cargo build -p piperine-abi -p piperine-digital-solver -p piperine-analog-solver -p piperine-solver -p piperin` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |

## Output

`Run sourcenatures` - exit 0

```
running 6 tests
test natures::vsignal_connected_to_an_electrical_port_is_conservative ... ok
test natures::an_undriven_top_signal_flow_port_is_driven_by_the_host_or_refused_at_the_run ... ok
test natures::a_signal_flow_node_with_one_driver_solves_and_loads_nothing ... ok
test natures::a_counter_over_a_project_byte_nature_commits_and_records ... ok
test natures::a_gain_chain_over_vsignal_gives_the_product_of_the_gains ... ok
test natures::a_project_nature_carrier_connects_to_a_port_of_the_same_nature ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 78 filtered out; finished in 8.37s

    Finished `test` profile [unoptimized] target(s) in 0.16s
     Running tests/source_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/a3df2ad65c29f96c/out/source_carriers-a3df2ad65c29f96c)
```

`Run typesnatures` - exit 0

```
test natures::a_flow_probe_of_a_signal_flow_node_is_e0206 ... ok
test natures::a_flow_contribution_to_a_signal_flow_node_is_e0413 ... ok
test natures::an_impl_resolve_makes_a_discrete_nature_resolved ... ok
test natures::connecting_byte_to_bit_u8_is_e0251_naming_both_natures ... ok
test natures::others_on_a_one_driver_carrier_is_e0224 ... ok
test natures::resolve_may_call_a_library_or_project_function ... ok
test natures::a_drive_no_impl_accepts_is_e0180_and_an_ambiguous_literal_e0181 ... ok
test natures::others_of_a_resolved_carrier_has_the_value_type ... ok
test natures::an_impure_resolve_is_e0203_naming_its_class ... ok
test natures::an_impl_resolve_of_another_shape_is_e0203 ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 51 filtered out; finished in 5.59s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/types_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/05d0cfe41110113e/out/types_analog-05d0cfe41110113e)
```

`Run sourceresolved` - exit 0

```
test resolved::a_loop_settling_on_its_first_pass_raises_nothing ... ok
test resolved::a_loop_that_does_not_settle_stops_the_run_with_e0511_naming_its_drives ... ok
test resolved::an_undriven_resolved_carrier_holds_resolve_of_no_drive ... ok
test resolved::a_released_ring_latches_nothing ... ok
test resolved::others_of_a_module_without_a_drive_is_the_value ... ok
test resolved::a_drive_change_that_leaves_the_value_fires_no_changed ... ok
test resolved::a_drive_without_initial_value_is_its_types_default_until_its_first_commit ... ok
test resolved::resolve_receives_the_drives_in_instance_path_order ... ok
test resolved::three_summing_drivers_give_their_sum_in_the_microstep_any_changes ... ok
test resolved::resolved_nets_run_at_the_microsteps_of_each_sweep_point_and_hold_in_ac ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 71 filtered out; finished in 16.48s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/source_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/a3df2ad65c29f96c/out/source_carriers-a3df2ad65c29f96c)
```

`Run elabnatures` - exit 0

```
test natures::drives_are_ordered_by_instance_path_segment_by_segment ... ok
test natures::a_loop_of_resolved_drives_across_instances_is_accepted ... ok
test natures::resolve_is_instantiated_once_per_drive_count ... ok
test natures::a_resolved_port_lowers_to_a_resolved_carrier_and_its_drive ... ok
test natures::a_loop_through_a_one_driver_carrier_across_instances_is_e0339 ... ok
test natures::two_driven_types_on_one_net_are_e0225 ... ok
test natures::a_node_meeting_a_nature_with_flow_is_not_counted ... ok
test natures::a_signal_flow_node_with_no_or_two_drivers_is_e0242 ... ok
test natures::an_initial_value_is_the_declaring_modules_first_drive_commit ... ok
test natures::a_resolved_drive_without_default_or_initial_value_is_e0187 ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 37 filtered out; finished in 2.23s

    Finished `test` profile [unoptimized] target(s) in 0.60s
     Running tests/elab_analog/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2bc09a24bfc47a27/out/elab_analog-2bc09a24bfc47a27)
```

`Run relax` - exit 0

```
running 5 tests
test relax::a_released_loop_keeps_no_earlier_level ... ok
test relax::a_relaxing_cycle_starts_absent_and_stops_within_drives_plus_one_passes ... ok
test relax::an_absent_drive_is_left_out_and_a_present_one_is_passed_whatever_its_value ... ok
test relax::an_unsettled_loop_is_e0511_naming_its_drives ... ok
test relax::a_drive_pin_ends_with_a_plain_driving_byte ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 113 filtered out; finished in 0.00s

   Compiling piperine-digital-solver v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-digital-solver)
    Finished `test` profile [unoptimized] target(s) in 4.18s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run sourcenets` - exit 0

```
test nets::a_keeper_drives_weak_unknown_until_it_sees_a_level_then_holds_it ... ok
test nets::a_match_over_options_and_a_resolve_walking_option_drives_run ... ok
test nets::two_carriers_of_one_instance_on_one_net_hold_two_drives ... ok
test nets::tran_drives_each_side_with_the_others_of_the_other ... ok
test nets::tgate_joins_while_select_high_or_select_complement_low ... ok
test nets::strongest_of_equal_drives_is_that_drive_in_any_order ... ok
test nets::strongest_gives_the_table_of_22_3_2 ... ok
test nets::tribuf_drives_strong_or_high_impedance ... ok
test nets::two_parallel_trans_carry_a_strong_level_and_stay_two_carriers ... ok
test nets::a_pull_wins_only_while_every_stronger_drive_is_released ... ok

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 59 filtered out; finished in 79.53s

    Finished `test` profile [unoptimized] target(s) in 0.14s
     Running tests/source_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/a3df2ad65c29f96c/out/source_carriers-a3df2ad65c29f96c)
```

`Run booknatures` - exit 0

```
test natures::e0310_a_one_driver_port_needs_a_direction ... ok
test natures::the_book_shows_the_natures_the_standard_library_gives ... ok
test natures::behavior_crosses_freely_inside_one_module ... ok
test natures::a_resistor_that_heats_itself_finds_the_temperature_where_power_in_equals_power_out ... ok
test natures::a_module_reaches_other_nodes_only_through_its_ports_and_gnd_is_everywhere ... ok
test natures::an_out_port_gives_the_initial_value ... ok
test natures::the_pulldown_alarm_prints_the_exercise_answer ... ok
test natures::the_stream_bundle_and_its_slice_run ... ok
test natures::the_alarm_prints_three_records_of_the_line ... ok
test natures::signals_of_every_family_run ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 339 filtered out; finished in 9.63s

    Finished `test` profile [unoptimized] target(s) in 0.12s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run clibook` - exit 0

```
test the_chapter_shows_fmt_and_says_comments_stay ... ok
test a_plot_draws_a_curve_and_a_legend_per_real_signal_and_a_lane_per_digital_one ... ok
test the_chapter_shows_the_session_options ... ok
test blinky_runs_to_its_stop_in_the_book ... ok
test the_clipper_runs_as_the_book_prints ... ok
test the_cycle_counter_prints_three_pulses ... ok
test the_plot_in_the_chapter_is_the_file_the_binary_writes ... ok
test the_chapter_runs_each_new_analysis ... ok
test the_rc_output_blocks_are_what_the_binary_prints ... ok
test every_cli_listing_of_the_book_is_what_the_binary_prints ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 52.20s

    Finished `test` profile [unoptimized] target(s) in 0.18s
     Running tests/book.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-cli/b72cda00a511f29c/out/book-b72cda00a511f29c)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.65s

    Finished `test` profile [unoptimized] target(s) in 1.52s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run speccodes` - exit 0

```
running 5 tests
test codes::every_owned_code_names_its_owner_and_construct ... ok
test codes::this_features_codes_are_all_raised ... ok
test codes::no_owned_code_is_raised ... ok
test codes::no_source_spells_p0002 ... ok
test codes::every_spec_code_is_raised_or_owned ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 26 filtered out; finished in 0.19s

    Finished `test` profile [unoptimized] target(s) in 0.21s
     Running tests/spec_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d156e94471890845/out/spec_structure-d156e94471890845)
```

`Run irresolved` - exit 0

```
running 4 tests
test resolved::a_resolved_signal_is_no_port_of_a_child_binding ... ok
test resolved::a_resolve_with_a_missing_count_or_another_type_is_refused ... ok
test resolved::a_resolution_whose_holders_do_not_fit_its_drives_is_refused ... ok
test resolved::a_resolved_net_is_built_checked_and_printed ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 145 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.04s
     Running tests/model/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-ir/828a6097b4de2b79/out/model-828a6097b4de2b79)
```

`Run interp` - exit 0

```
test frozen::a_param_of_another_type_is_refused_naming_the_transpiled_backend ... ok
test frozen::a_table_expression_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_operator_by_name ... ok
test frozen::each_generics_form_is_refused_by_name ... ok
test frozen::an_analog_body_without_new_forms_still_runs_on_the_interpreter ... ok
test frozen::each_number_width_is_refused_by_name ... ok
test frozen::the_level_nodes_are_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_analog_structure_form_by_name ... ok
test frozen::each_composite_values_form_is_refused_by_name ... ok
test frozen::the_interpreter_refuses_each_new_form_by_name ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 42 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/interpreter/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-interpreter/362de4d52f6a1a21/out/interpreter-362de4d52f6a1a21)
```

`Run planshape` - exit 0

```
test digital_shape::an_if_lists_its_then_statement_before_its_else ... ok
test digital_shape::a_guard_or_a_decision_adds_no_read_and_no_resolution_pin ... ok
test digital_shape::an_event_is_an_event_pin_and_its_function ... ok
test digital_shape::a_drive_is_a_discrete_function ... ok
test digital_shape::a_reaction_lists_its_events_reads_and_statements ... ok
test digital_shape::carriers_are_discrete_pins_that_hold_the_value_only ... ok
test digital_shape::every_record_layout_holds_its_declared_fields_only ... ok
test digital_shape::the_drive_layout_appends_a_plain_driving_byte ... ok
test digital_shape::only_a_literal_positive_delay_is_later ... ok
test digital_shape::every_buck_slice_shape_validates ... ok

test result: ok. 20 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 0.02s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/shape/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-plan/51d8e75802b97161/out/shape-51d8e75802b97161)
```

`Run transresolve` - exit 0

```
running 2 tests
test resolve::resolve_calls_the_instance_of_the_present_count ... ok
test resolve::a_drive_write_marks_the_drive_present ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 27 filtered out; finished in 1.27s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-transpile/91c44e7abad16b32/out/digital-91c44e7abad16b32)
```

`Run prototran` - exit 0

```
test protocol_transient::an_off_grid_step_lands_on_the_tick_grid ... ok
test protocol_transient::crossing_retries_count_toward_the_rejection_cap ... ok
test protocol_transient::no_landing_means_one_attempt_to_the_proposed_time ... ok
test protocol_transient::no_unknowns_means_no_attempt ... ok
test protocol_transient::settle_runs_at_time_points_and_at_the_stop_time_only ... ok
test protocol_transient::the_proposal_sees_the_next_due_time ... ok
test protocol_transient::the_step_after_a_settle_commit_is_a_landing_and_restarts ... ok
test protocol_transient::consecutive_rejections_beyond_the_cap_fail_loud ... ok
test protocol_transient::an_unsettled_loop_is_e0511_naming_its_drives ... ok

test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 46 filtered out; finished in 0.00s

   Compiling piperine-solver v0.4.0 (/home/keslarek/Git/piperine-clarity/crates/piperine-solver)
    Finished `test` profile [unoptimized] target(s) in 2.25s
     Running tests/protocol/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-solver/6cf274c577571c73/out/protocol-6cf274c577571c73)
```

`Run bookmodules` - exit 0

```
test modules::the_lowpass_module_runs_over_the_generic_integrator ... ok
test modules::a_ladder_written_out_runs_an_operating_point_and_a_dc_sweep ... ok
test modules::e0320_a_block_names_a_param_the_module_does_not_have ... ok
test modules::the_half_reactions_report_each_stage_in_time_order ... ok
test modules::the_pi_controller_runs_with_its_generic_idt ... ok
test modules::the_memory_bank_of_bundle_cells_runs ... ok
test modules::the_ladder_runs_for_an_operating_point_and_a_sweep ... ok
test modules::the_switched_capacitor_integrator_is_a_netlist_that_runs ... ok
test modules::the_swappable_mosfet_listing_runs ... ok
test modules::the_multiplicity_listing_runs_as_four_in_parallel ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 12.19s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookdigital` - exit 0

```
test digital::without_its_delay_the_book_latch_is_a_loop_e0339 ... ok
test digital::the_debouncer_flips_once_at_the_fourth_clean_sample ... ok
test digital::the_phase_detector_runs_assignment_and_events_read_as_bools ... ok
test digital::the_pwm_latches_its_duty_word_at_the_wrap ... ok
test digital::a_pipeline_in_one_reaction_reads_every_register_before_the_edge ... ok
test digital::the_set_reset_latch_needs_no_reaction ... ok
test digital::the_debouncer_pwm_and_pwm_check_print_their_records ... ok
test digital::the_irq_line_runs_on_its_resolved_nature ... ok
test digital::the_emit_prints_the_same_first_in_the_middle_or_last ... ok
test digital::the_four_worked_nets_give_the_tables_of_function_4 ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 332 filtered out; finished in 19.88s

    Finished `test` profile [unoptimized] target(s) in 0.15s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookcorestd` - exit 0

```
test core_std::the_rc_module_of_the_carriers_part_runs ... ok
test core_std::the_probe_writes_a_check_and_a_log_record ... ok
test core_std::a_crates_own_vt_replaces_the_library_one ... ok
test core_std::the_pad_drives_its_node_and_reads_it_back ... ok
test core_std::the_watchdog_builds_with_its_u16_param ... ok
test core_std::the_tour_module_runs_its_analog_and_digital_blocks ... ok
test core_std::the_probes_have_the_short_names_the_nature_gives ... ok
test core_std::the_watchdog_ends_the_run_at_the_fourth_edge_with_the_button_held ... ok
test core_std::the_resolved_line_runs_on_its_nature ... ok
test core_std::the_register_with_a_setup_check_runs ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 337 filtered out; finished in 12.20s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookinventory` - exit 0

```
test inventory_guard::a_marked_file_joins_its_blocks ... ok
test inventory_guard::every_block_of_the_book_has_one_row ... ok
test inventory_guard::the_gaps_guard_names_a_missing_and_an_extra_row ... ok
test inventory_guard::the_owner_and_disputed_rules_name_what_they_break ... ok
test inventory_guard::the_guard_names_a_block_without_a_row_and_a_row_naming_no_test ... ok
test inventory_guard::no_block_row_is_pending ... ok
test inventory_guard::run_rows_name_tests_that_run_their_model ... ok
test inventory_guard::every_row_names_an_existing_test ... ok
test inventory_guard::the_book_reads_every_block ... ok
test inventory_guard::the_book_uses_no_removed_name ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 0.17s

    Finished `test` profile [unoptimized] target(s) in 0.11s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run typesgenmod` - exit 0

```
test generic_modules::a_nature_parameter_bound_by_resolve_is_a_resolved_carrier_in_the_body ... ok
test generic_modules::an_underscore_generic_argument_is_inferred ... ok
test generic_modules::two_natures_for_one_nature_parameter_are_e0180_naming_both ... ok
test generic_modules::a_generic_module_body_is_checked_once_at_its_definition ... ok
test generic_modules::const_expressions_in_written_types_are_accepted_everywhere ... ok
test generic_modules::a_resolve_bound_takes_one_or_two_arguments_and_a_nature ... ok
test generic_modules::behavior_names_that_differ_are_e0403_naming_both_lists ... ok
test generic_modules::a_behavior_block_binds_its_modules_generic_names ... ok
test generic_modules::a_param_of_a_type_parameter_is_typed_under_its_bounds ... ok
test generic_modules::generic_module_arguments_are_explicit_or_inferred ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 75 filtered out; finished in 2.59s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/types_generics/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/fc85639d5ddd62d7/out/types_generics-fc85639d5ddd62d7)
```

`Run typesaggregates` - exit 0

```
test aggregates::composite_params_and_record_fields_type_check ... ok
test aggregates::derived_traits_give_comparison_and_default ... ok
test aggregates::a_carried_type_without_repr_is_e0112 ... ok
test aggregates::two_sites_giving_a_field_two_composite_types_is_e0605 ... ok
test aggregates::struct_expressions_and_field_reads_type_check ... ok
test aggregates::every_struct_form_is_a_value_type ... ok
test aggregates::payload_enums_build_and_match ... ok
test aggregates::tuples_and_tuple_patterns_type_check ... ok
test aggregates::composite_carriers_type_check ... ok
test aggregates::the_array_iterator_and_range_rows_type_check ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 33 filtered out; finished in 4.97s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/types_patterns/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/9aa65b31ba50b6d5/out/types_patterns-9aa65b31ba50b6d5)
```

`Run sourcelogic` - exit 0

```
test logic::logic_and_matches_bits_give_the_table_values ... ok
test logic::logic_lays_out_two_planes ... ok
test logic::logic_reads_a_four_state_pattern ... ok
test logic::same_compares_the_four_states ... ok
test logic::or_follows_the_four_state_table ... ok
test logic::not_follows_the_four_state_table ... ok
test logic::the_tables_hold_at_sixty_four_levels ... ok
test logic::shifts_move_states_and_fill_with_zero ... ok
test logic::the_four_tests_of_a_logic ... ok
test logic::xor_follows_the_four_state_table ... ok

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 30 filtered out; finished in 23.89s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/source_stdlib/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/5d108c490ac032d6/out/source_stdlib-5d108c490ac032d6)
```

`Run hostpatterns` - exit 0

```
running 9 tests
test host_patterns::a_pattern_lays_out_its_two_planes_highest_level_first ... ok
test host_patterns::a_bad_character_and_a_wrong_length_are_e0702 ... ok
test host_patterns::a_refused_pattern_changes_nothing ... ok
test host_patterns::the_host_drives_a_four_state_in_port ... ok
test host_patterns::a_timed_pattern_lands_at_its_time ... ok
test host_patterns::a_logic_param_is_set_by_its_pattern ... ok
test host_patterns::the_host_drive_of_a_resolved_port_is_the_net_when_it_is_the_only_drive ... ok
test host_patterns::a_logic_param_of_any_width_is_set_exactly_by_its_pattern ... ok
test host_patterns::a_logic_param_of_any_width_is_set_exactly_by_its_leaves ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 52 filtered out; finished in 6.58s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/host/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/f2e8c353f6cafc30/out/host-f2e8c353f6cafc30)
```

`Run elabgenmod` - exit 0

```
running 6 tests
test generic_modules::a_generic_module_passing_its_resolved_nature_on_lowers_its_inner_instances_at_the_nature ... ok
test generic_modules::a_param_read_by_a_generic_argument_or_a_length_is_structural ... ok
test generic_modules::a_resolved_nature_parameter_lowers_to_a_resolved_carrier_of_the_instance_nature ... ok
test generic_modules::a_false_module_where_is_e0304_naming_the_instance ... ok
test generic_modules::one_body_per_distinct_module_instance_and_the_pom_as_written ... ok
test generic_modules::a_chain_of_growing_module_arguments_is_e0341 ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 187 filtered out; finished in 0.87s

    Finished `test` profile [unoptimized] target(s) in 0.10s
     Running tests/elab_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/1f83e3ac52934c1e/out/elab_structure-1f83e3ac52934c1e)
```
