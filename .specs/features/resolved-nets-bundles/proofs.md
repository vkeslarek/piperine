# resolved-nets-bundles proofs

**HEAD**: 68b70ac93
**Tree**: clean
**Shell**: /bin/sh
**Result**: 75 pass, 0 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run pombundles / test a_struct_of_carriers_is_a_bundle ... ok` | pass |
| C2 | `run pombundles / test one_driver_fields_carry_a_direction_and_no_other_field_does ... ok` | pass |
| C3 | `run pombundles / test a_struct_mixing_carrier_and_value_fields_is_e0260 ... ok` | pass |
| C4 | `run pombundles / test a_misplaced_or_missing_field_direction_is_e0261 ... ok` | pass |
| C5 | `run pombundles / test flip_out_and_nested_directions_are_e0262 ... ok` | pass |
| C6 | `run pombundles / test a_bundle_declared_as_a_value_is_e0264 ... ok` | pass |
| C7 | `run typesbundles / test a_producer_drives_out_fields_and_reads_in_fields ... ok` | pass |
| C8 | `run typesbundles / test flip_swaps_every_one_driver_direction_nested_included ... ok` | pass |
| C9 | `run typesbundles / test an_observer_reads_every_one_driver_field ... ok` | pass |
| C10 | `run elabbundles / test two_producers_of_one_field_is_e0220_naming_its_path ... ok` | pass |
| C11 | `run typesbundles / test driving_an_input_field_is_e0222 ... ok` | pass |
| C12 | `run sourcebundles / test a_producer_consumer_and_observer_run_three_beats ... ok` | pass |
| C13 | `run sourcebundles / test a_bundle_carrier_connects_field_by_field ... ok` | pass |
| C14 | `run sourcebundles / test a_cell_literal_connects_each_named_field ... ok` | pass |
| C15 | `run typesbundles / test a_literal_field_of_another_nature_is_e0263 ... ok` | pass |
| C16 | `run typesbundles / test a_literal_outside_a_connection_or_a_bundle_operand_is_e0264 ... ok` | pass |
| C17 | `run sourcebundles / test a_diff_bundle_connects_its_nodes_like_ports ... ok` | pass |
| C18 | `run sourcebundles / test field_commits_definitions_and_methods_follow_section_5 ... ok` | pass |
| C19 | `run typesbundles / test a_carrier_method_on_a_field_applies_to_that_field ... ok` | pass |
| C20 | `run pombundles / test a_carrier_method_on_a_whole_bundle_is_e0211 ... ok` | pass |
| C21 | `run typesbundles / test self_on_a_bundle_is_a_read_only_handle ... ok` | pass |
| C22 | `run sourcebundles / test bundles::differential_voltage_method_on_a_diff_bundle_gives_the_differential_voltage ` | pass |
| C23 | `run sourcebundles / test beat_fires_on_rising_edges_with_valid_and_ready ... ok` | pass |
| C24 | `run typesbundles / test a_write_through_a_bundle_handle_is_e0133 ... ok` | pass |
| C25 | `run sourcebundles / test nested_bundles_apply_flip_recursively ... ok` | pass |
| C26 | `run sourcebundles / test every_view_may_drive_a_resolved_field ... ok` | pass |
| C27 | `run sourcebundles / test a_generic_bundle_is_instantiated_per_type_argument ... ok` | pass |
| C28 | `run sourcebundles / test an_array_of_bundles_connects_each_element_field_by_field ... ok` | pass |
| C29 | `run apimetadata / test a_bundle_field_is_named_by_its_dotted_path ... ok` | pass |
| C30 | `run pomreflect / test a_bundle_port_reflects_its_type_and_view ... ok` | pass |
| C31 | `run ledger / test every_retired_check_is_recorded ... ok` | pass |
| C32 | `run speccodes / test no_owned_code_is_raised ... ok` | pass |
| C33 | `run typesbundles / test a_bundle_port_is_not_a_value_input ... ok` | pass |
| C34 | `run booknatures / test the_stream_bundle_and_its_slice_run ... ok` | pass |
| C37 | `run bookmodules / test the_memory_bank_of_bundle_cells_runs ... ok` | pass |
| C37 | `run bookcheatsheet_cheat_sheet / test cheat_sheet::the_template_card_runs ... ok` | pass |
| C35 | `run bookinventory / test refused_rows_and_gaps_section_11_agree ... ok` | pass |
| C36 | `run elabbundles / test a_bundle_port_lowers_to_one_carrier_per_leaf_field_by_path ... ok` | pass |
| C38 | `run typesbundles / test an_element_index_that_is_a_loop_variable_is_an_element_of_the_array ... ok` | pass |
| C38 | `run elabbundles / test a_loop_variable_index_folds_to_the_element_of_each_iteration ... ok` | pass |
| C38 | `run elabbundles / test a_loop_that_gives_one_element_twice_is_e0220_naming_it ... ok` | pass |
| C38 | `run sourcebundles / test an_element_index_that_is_a_loop_variable_folds_per_iteration ... ok` | pass |
| C39 | `run typesbundles / test an_array_of_carriers_as_a_field_is_driven_and_read_by_index ... ok` | pass |
| C39 | `run elabbundles / test an_array_field_of_carriers_binds_whole_and_is_written_by_element ... ok` | pass |
| C39 | `run sourcebundles / test an_array_of_carriers_as_a_field_is_driven_and_read_by_index ... ok` | pass |
| C40 | `run typesbundles / test a_constant_parameter_in_an_array_length_of_a_field_is_replaced_by_its_argument ... ok` | pass |
| C40 | `run elabbundles / test a_constant_parameter_in_an_array_length_of_a_field_is_the_argument_of_each_port ... ok` | pass |
| C40 | `run sourcebundles / test a_constant_parameter_in_an_array_length_of_a_field_gives_its_argument_of_carriers ...` | pass |
| C41 | `run typesbundles / test an_array_of_bundles_of_a_generic_length_is_typed_per_instance ... ok` | pass |
| C41 | `run elabbundles / test an_array_of_bundles_of_a_generic_length_has_the_length_of_each_instance ... ok` | pass |
| C41 | `run elabbundles / test a_computed_length_of_an_array_of_bundles_is_folded_per_instance ... ok` | pass |
| C41 | `run sourcebundles / test an_array_of_bundles_of_a_generic_length_runs_with_each_length ... ok` | pass |
| C41 | `run sourcebundles / test a_generation_loop_drives_each_element_of_an_array_of_bundles_by_its_index ... ok` | pass |
| C41 | `run sourcebundles / test an_array_of_bundles_of_a_computed_length_runs ... ok` | pass |
| C41 | `run sourcebundles / test an_array_of_flipped_streams_completes_a_handshake_per_lane ... ok` | pass |
| C42 | `run typesbundles / test two_producers_of_one_element_of_an_array_of_bundles_is_e0220_naming_it ... ok` | pass |
| C42 | `run typesbundles / test an_element_of_an_array_of_bundles_no_producer_drives_is_e0187_naming_it ... ok` | pass |
| C42 | `run elabbundles / test a_second_producer_of_one_element_in_a_generic_instance_is_e0220_naming_it ... ok` | pass |
| C42 | `run elabbundles / test an_element_no_iteration_drives_in_a_generic_instance_is_e0187_naming_it ... ok` | pass |
| C43 | `run apimetadata / test a_field_of_an_element_of_an_array_of_bundles_is_named_element_first ... ok` | pass |
| C43 | `run elabbundles / test a_node_field_of_an_array_of_bundles_is_one_array_of_nodes ... ok` | pass |
| C43 | `run elabbundles / test a_loop_variable_index_folds_to_the_element_of_each_iteration ... ok` | pass |
| C44 | `run msl_parser / test a_struct_field_takes_an_initial_value_after_its_type ... ok` | pass |
| C44 | `run pombundles / test an_initial_value_belongs_to_an_out_field_of_a_bundle ... ok` | pass |
| C44 | `run typesbundles / test a_field_default_is_the_initial_value_of_the_carrier_its_producer_commits ... ok` | pass |
| C44 | `run typesbundles / test a_consumer_commits_the_in_field_its_flip_view_drives_from_the_field_default ... ok` | pass |
| C44 | `run elabbundles / test a_field_default_is_the_initial_value_of_the_leaf_a_view_makes_out ... ok` | pass |
| C44 | `run elabbundles / test an_in_field_default_is_the_initial_value_of_the_consumers_leaf ... ok` | pass |
| C44 | `run sourcebundles / test a_bit_field_with_a_default_is_written_by_commits ... ok` | pass |
| C44 | `run sourcebundles / test a_consumer_commits_a_bit_field_its_flip_view_drives_from_the_field_default ... ok` | pass |
| C45 | `run digitalinstant / test a_pulse_of_an_element_of_an_array_net_is_passing_as_its_windows ... ok` | pass |
| C45 | `run sourcewraps / test a_pulse_of_an_element_the_analog_side_reads_is_read_by_a_zero_width_solve ... ok` | pass |
| C45 | `run sourcewraps / test an_element_that_changes_beside_a_scalar_pulse_is_read_at_its_value ... ok` | pass |
| Build | `cargo build -p piperine-abi -p piperine-digital-solver -p piperine-analog-solver -p piperine-solver -p piperin` | pass |
| Build | `cargo test -p piperine-repository-guards --test suite suite_hygiene::` | pass |

## Output

`Run pombundles` - exit 0

```
running 8 tests
test bundles::a_struct_mixing_carrier_and_value_fields_is_e0260 ... ok
test bundles::one_driver_fields_carry_a_direction_and_no_other_field_does ... ok
test bundles::flip_out_and_nested_directions_are_e0262 ... ok
test bundles::a_misplaced_or_missing_field_direction_is_e0261 ... ok
test bundles::a_struct_of_carriers_is_a_bundle ... ok
test bundles::a_carrier_method_on_a_whole_bundle_is_e0211 ... ok
test bundles::an_initial_value_belongs_to_an_out_field_of_a_bundle ... ok
test bundles::a_bundle_declared_as_a_value_is_e0264 ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 287 filtered out; finished in 1.36s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run typesbundles` - exit 0

```
test bundles::a_literal_outside_a_connection_or_a_bundle_operand_is_e0264 ... ok
test bundles::a_literal_field_of_another_nature_is_e0263 ... ok
test bundles::a_field_default_is_the_initial_value_of_the_carrier_its_producer_commits ... ok
test bundles::bundles_of_different_types_do_not_connect ... ok
test bundles::an_element_index_that_is_a_loop_variable_is_an_element_of_the_array ... ok
test bundles::driving_an_input_field_is_e0222 ... ok
test bundles::two_producers_of_one_element_of_an_array_of_bundles_is_e0220_naming_it ... ok
test bundles::self_on_a_bundle_is_a_read_only_handle ... ok
test bundles::an_array_of_bundles_of_a_generic_length_is_typed_per_instance ... ok
test bundles::flip_swaps_every_one_driver_direction_nested_included ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 54 filtered out; finished in 4.02s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/types_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d90e9defa63663f6/out/types_carriers-d90e9defa63663f6)
```

`Run elabbundles` - exit 0

```
test bundles::a_template_placed_through_a_bound_has_the_bundle_in_the_bounds_view ... ok
test bundles::a_second_producer_of_one_element_in_a_generic_instance_is_e0220_naming_it ... ok
test bundles::a_field_default_is_the_initial_value_of_the_leaf_a_view_makes_out ... ok
test bundles::an_element_no_iteration_drives_in_a_generic_instance_is_e0187_naming_it ... ok
test bundles::an_array_field_of_carriers_binds_whole_and_is_written_by_element ... ok
test bundles::an_observer_view_adds_no_drive ... ok
test bundles::an_array_of_bundles_of_a_generic_length_has_the_length_of_each_instance ... ok
test bundles::an_in_field_default_is_the_initial_value_of_the_consumers_leaf ... ok
test bundles::a_constant_parameter_in_an_array_length_of_a_field_is_the_argument_of_each_port ... ok
test bundles::two_producers_of_one_field_is_e0220_naming_its_path ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 78 filtered out; finished in 1.32s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/elab_digital/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/69f123a7339089c6/out/elab_digital-69f123a7339089c6)
```

`Run sourcebundles` - exit 0

```
test bundles::a_generic_bundle_is_instantiated_per_type_argument ... ok
test bundles::an_array_of_bundles_of_a_computed_length_runs ... ok
test bundles::an_array_of_flipped_streams_completes_a_handshake_per_lane ... ok
test bundles::an_array_of_carriers_as_a_field_is_driven_and_read_by_index ... ok
test bundles::beat_fires_on_rising_edges_with_valid_and_ready ... ok
test bundles::an_element_index_that_is_a_loop_variable_folds_per_iteration ... ok
test bundles::nested_bundles_apply_flip_recursively ... ok
test bundles::field_commits_definitions_and_methods_follow_section_5 ... ok
test bundles::an_array_of_bundles_of_a_generic_length_runs_with_each_length ... ok
test bundles::every_view_may_drive_a_resolved_field ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 62 filtered out; finished in 17.97s

    Finished `test` profile [unoptimized] target(s) in 0.09s
     Running tests/source_carriers/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/a3df2ad65c29f96c/out/source_carriers-a3df2ad65c29f96c)
```

`Run apimetadata` - exit 0

```
running 8 tests
test metadata::a_flow_of_several_contributions_is_e0801 ... ok
test metadata::metadata_runs_no_analysis ... ok
test metadata::metadata_lists_every_param_with_type_value_where_and_structural ... ok
test metadata::a_field_of_an_element_of_an_array_of_bundles_is_named_element_first ... ok
test metadata::the_flow_of_a_single_flow_contribution_prints ... ok
test metadata::a_param_prints_its_value_in_every_row ... ok
test metadata::a_bundle_field_is_named_by_its_dotted_path ... ok
test metadata::metadata_lists_ports_and_streams ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 63 filtered out; finished in 5.47s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/session/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-api/602b541919feb886/out/session-602b541919feb886)
```

`Run pomreflect` - exit 0

```
test reflect::references_navigate_to_declarations ... ok
test reflect::sar_adc_instances_name_their_modules ... ok
test reflect::writers_are_definitions_and_commits ... ok
test reflect::json_is_deterministic ... ok
test reflect::types_list_their_impls_and_methods ... ok
test reflect::from_json_reads_back_a_valid_design ... ok
test reflect::from_json_rejects_a_corrupted_design ... ok
test reflect::from_json_never_panics_on_a_corrupted_field ... ok
test reflect::gallery_signals_are_declared_in_their_module ... ok
test reflect::resolution_creates_no_node ... ok

test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 262 filtered out; finished in 10.49s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/pom/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/2736e58bc5f53e0b/out/pom-2736e58bc5f53e0b)
```

`Run ledger` - exit 0

```
running 4 tests
test every_inventory_row_names_a_test_that_exists ... ok
test every_retired_check_is_recorded ... ok
test the_parity_oracles_are_not_reduced ... ok
test every_proof_names_a_test_that_exists ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.26s

    Finished `test` profile [unoptimized] target(s) in 0.03s
     Running tests/proof_ledger.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-repository-guards/ec42828586d20688/out/proof_ledger-ec42828586d20688)
```

`Run speccodes` - exit 0

```
running 5 tests
test codes::every_owned_code_names_its_owner_and_construct ... ok
test codes::this_features_codes_are_all_raised ... ok
test codes::no_source_spells_p0002 ... ok
test codes::no_owned_code_is_raised ... ok
test codes::every_spec_code_is_raised_or_owned ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 26 filtered out; finished in 0.18s

    Finished `test` profile [unoptimized] target(s) in 0.06s
     Running tests/spec_structure/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/d156e94471890845/out/spec_structure-d156e94471890845)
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
test natures::the_alarm_prints_three_records_of_the_line ... ok
test natures::the_stream_bundle_and_its_slice_run ... ok
test natures::signals_of_every_family_run ... ok

test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 339 filtered out; finished in 7.24s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookmodules` - exit 0

```
test modules::e0320_a_block_names_a_param_the_module_does_not_have ... ok
test modules::e0340_a_generation_range_read_from_a_signal ... ok
test modules::a_ladder_written_out_runs_an_operating_point_and_a_dc_sweep ... ok
test modules::the_memory_bank_of_bundle_cells_runs ... ok
test modules::the_half_reactions_report_each_stage_in_time_order ... ok
test modules::the_ladder_runs_for_an_operating_point_and_a_sweep ... ok
test modules::the_pi_controller_runs_with_its_generic_idt ... ok
test modules::the_switched_capacitor_integrator_is_a_netlist_that_runs ... ok
test modules::the_swappable_mosfet_listing_runs ... ok
test modules::the_multiplicity_listing_runs_as_four_in_parallel ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 10.31s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookcheatsheet_cheat_sheet` - exit 0

```
test cheat_sheet::the_nature_card_is_the_standard_librarys ... ok
test cheat_sheet::the_analog_card_runs ... ok
test cheat_sheet::the_body_items_card_runs_with_its_generation ... ok
test cheat_sheet::the_digital_card_runs ... ok
test cheat_sheet::the_module_card_runs_for_its_const_generic_without_its_value_input ... ok
test cheat_sheet::the_template_card_runs ... ok
test cheat_sheet::the_module_card_runs_with_its_value_input_and_its_out_carrier ... ok
test cheat_sheet::the_debug_prints_card_runs_with_its_analog_trace ... ok
test cheat_sheet::the_files_card_runs ... ok
test cheat_sheet::a_name_of_yours_hides_the_library_but_not_the_core ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 347 filtered out; finished in 6.97s

    Finished `test` profile [unoptimized] target(s) in 0.08s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run bookinventory` - exit 0

```
test inventory_guard::no_block_row_is_pending ... ok
test inventory_guard::the_owner_and_disputed_rules_name_what_they_break ... ok
test inventory_guard::the_gaps_guard_names_a_missing_and_an_extra_row ... ok
test inventory_guard::a_model_across_blocks_names_one_test ... ok
test inventory_guard::the_guard_names_a_block_without_a_row_and_a_row_naming_no_test ... ok
test inventory_guard::every_block_of_the_book_has_one_row ... ok
test inventory_guard::run_rows_name_tests_that_run_their_model ... ok
test inventory_guard::every_row_names_an_existing_test ... ok
test inventory_guard::the_book_reads_every_block ... ok
test inventory_guard::the_book_uses_no_removed_name ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 336 filtered out; finished in 0.11s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/book/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine/f972e9453a55b7d1/out/book-f972e9453a55b7d1)
```

`Run msl_parser` - exit 0

```
test parser::negative_literal_is_a_const_generic_argument ... ok
test parser::docs_and_attributes_attach_to_hardware_items ... ok
test parser::contribution_commit_at_any_depth ... ok
test parser::function_pointer_types_parse ... ok
test parser::contextual_keywords_are_identifiers_outside_nature ... ok
test parser::unknown_is_an_ordinary_name ... ok
test parser::inherited_rust_forms_parse ... ok
test parser::inherited_rust_forms_parse_items ... ok
test parser::inherited_rust_forms_parse_expressions ... ok
test parser::every_production_parses_with_span ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 97 filtered out; finished in 0.05s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/msl/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-language/b0812aff9957e082/out/msl-b0812aff9957e082)
```

`Run digitalinstant` - exit 0

```
test instant::previous_is_the_value_before_the_microstep ... ok
test instant::the_last_plain_commit_of_a_microstep_is_the_value ... ok
test instant::a_settle_commit_with_an_advancing_delay_is_an_ordinary_commit ... ok
test instant::a_reopened_instant_reports_only_what_passes_after_the_reading ... ok
test instant::settle_records_carry_the_last_microstep_index ... ok
test instant::start_at_commits_initial_value_at_its_tick ... ok
test instant::the_traced_instant_of_section_15_1 ... ok
test instant::start_commits_initializers_and_fires_start ... ok
test instant::two_commits_to_one_net_settle_to_one_write ... ok
test instant::an_instant_that_never_goes_quiet_is_e0501_naming_the_nets ... ok

test result: ok. 30 passed; 0 failed; 0 ignored; 0 measured; 88 filtered out; finished in 0.01s

    Finished `test` profile [unoptimized] target(s) in 0.05s
     Running tests/engine/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-digital-solver/c1f276f3c77f4177/out/engine-c1f276f3c77f4177)
```

`Run sourcewraps` - exit 0

```
running 5 tests
test wraps::idtmod_wraps_its_integral_into_the_range_at_every_wrap ... ok
test wraps::an_element_that_changes_beside_a_scalar_pulse_is_read_at_its_value ... ok
test wraps::a_pulse_of_an_element_the_analog_side_reads_is_read_by_a_zero_width_solve ... ok
test wraps::a_change_made_after_a_zero_width_solve_is_read_once_at_its_value ... ok
test wraps::a_zero_delay_glitch_gains_no_area_at_any_step ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 64 filtered out; finished in 5.06s

    Finished `test` profile [unoptimized] target(s) in 0.07s
     Running tests/source_behavior/main.rs (/var/tmp/piperine-clarity-target/debug/build/piperine-parity/0647a2a853560f50/out/source_behavior-0647a2a853560f50)
```
